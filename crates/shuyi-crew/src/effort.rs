//! What each command under `shuyi-crew run` took (ticket 0230): its CPU,
//! its wall time and its share, the last few of each command line kept in
//! the store, and one line on standard error when a command looks odd.
//!
//! It only speaks. Nothing here stops a command, changes its exit code, or
//! says that a row couldn't be read or written.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::store::Store;
use crate::usage_cmd::now;

/// The rows' file, in the store.
const ROWS: &str = "effort.json";

/// The rows kept of one command line.
const KEPT: usize = 20;

/// The command lines kept, those run last: one that names a new path each
/// time must not grow the file without end.
const LINES: usize = 200;

/// The earlier rows a command is compared with, at least: the fifth row is
/// the first that is.
const EARLIER: usize = 4;

/// The CPU, and the wall time beside other runs, below which nothing is
/// odd.
const MINUTE_MS: u64 = 60_000;

/// The rows `run --report` prints, at most.
const SHOWN: usize = 40;

/// How long a row waits for the store's lock before it is given up.
const LOCK_SECS: u64 = 1;

/// One command that ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// What tells its command line from the others ([`key`]).
    pub key: String,
    /// That line without its values ([`outline`]).
    pub command: String,
    /// The CPU it and all it started used; none where it wasn't measured.
    pub cpu_ms: Option<u64>,
    /// The time it took.
    pub wall_ms: u64,
    /// The cores of its share.
    pub jobs: u32,
    /// The machine's cores.
    pub cores: u32,
    /// The other runs at work when it started.
    pub others: u32,
    /// When it ended, in seconds since the Unix epoch.
    pub at: u64,
}

impl Row {
    /// The row of a command that ends now.
    pub fn new(args: &[&str], cpu: Option<Duration>, wall: Duration) -> Self {
        Self {
            key: key(args),
            command: outline(args),
            cpu_ms: cpu.map(millis),
            wall_ms: millis(wall),
            jobs: 0,
            cores: 0,
            others: 0,
            at: now(),
        }
    }

    /// The part of the machine it used, in percent: its CPU over that of
    /// all the cores while it ran.
    fn percent(&self) -> Option<u64> {
        let all = self.wall_ms.checked_mul(u64::from(self.cores))?;
        self.cpu_ms?.saturating_mul(100).checked_div(all)
    }
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// Keeps `row` in the store of the clone `root` is in, and says on standard
/// error when it looks odd beside the rows before it. Nothing in a clone
/// with no store, and nothing when the file can't be read or written.
pub fn record(root: &Path, row: Row) {
    if let Some(line) = store(root).and_then(|store| add(&store, row)) {
        say(&mut std::io::stderr(), &line);
    }
}

/// Writes `line` to `out`. Not `eprintln!`, which panics when nobody reads
/// standard error: the command's exit code stays its own.
fn say(out: &mut impl std::io::Write, line: &str) {
    let _ = writeln!(out, "shuyi-crew: {line}");
}

/// Adds `row` to the rows of `store`: what is odd about it, once it is
/// written. The caller says it, so a standard error nobody drains never
/// holds the store's lock.
fn add(store: &Store, row: Row) -> Option<String> {
    let _lock = store.lock_within(LOCK_SECS).ok()?;
    let mut rows = read(store);
    let line = odd(&row, &rows);
    rows.push(row);
    keep(&mut rows);
    write(store, &rows).ok()?;
    line
}

/// The tools whose first word is a subcommand or a target, which a row
/// keeps. After any other program a word may be a password.
const TOOLS: [&str; 10] = [
    "bun", "cargo", "dotnet", "go", "just", "make", "ninja", "npm", "pnpm", "yarn",
];

/// What a row keeps of a command line: the program's name, the word right
/// after one of [`TOOLS`], and the names of the flags. Any other argument is
/// `…`: the file outlives the command, and a password has no shape to know
/// it by.
fn outline(args: &[&str]) -> String {
    let Some((program, args)) = args.split_first() else {
        return String::new();
    };
    let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let tool = name.split('.').next().unwrap_or_default();
    let mut words = vec![name.to_owned()];
    for (n, arg) in args.iter().enumerate() {
        let is_word = arg.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        let word = if let Some(long) = arg.strip_prefix("--") {
            match long.split_once('=') {
                Some((flag, _)) => format!("--{flag}=…"),
                None => (*arg).to_owned(),
            }
        } else if arg.starts_with('-') {
            // A short flag may have its value on it: `-psecret`.
            arg.chars().take(2).collect()
        } else if n == 0 && is_word && TOOLS.contains(&tool) {
            (*arg).to_owned()
        } else {
            "…".to_owned()
        };
        if word != "…" || words.last().is_none_or(|last| last != "…") {
            words.push(word);
        }
    }
    words.join(" ")
}

/// What tells the command line `args` from every other, where each argument
/// ends too: the start of its SHA-256.
fn key(args: &[&str]) -> String {
    let mut hash = Sha256::new();
    for arg in args {
        hash.update(arg.as_bytes());
        hash.update([0]);
    }
    hash.finalize()
        .iter()
        .take(6)
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// The store of the clone `root` is in, when there is one: a command alone
/// makes none.
fn store(root: &Path) -> Option<Store> {
    let dir = shuyi_crew::git::common_dir(root)
        .ok()?
        .join(crate::store::DIR);
    if dir.is_dir() {
        Store::at(dir).ok()
    } else {
        None
    }
}

/// The rows, oldest first; none where the file is missing or doesn't read,
/// so a broken one starts anew.
fn read(store: &Store) -> Vec<Row> {
    fs::read_to_string(store.dir().join(ROWS))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes them beside, then renames over, so a reader sees the old or the
/// new.
fn write(store: &Store, rows: &[Row]) -> std::io::Result<()> {
    let file = store.dir().join(ROWS);
    let new = file.with_extension(format!("{}.new", std::process::id()));
    let written = serde_json::to_string(rows)
        .map_err(std::io::Error::other)
        .and_then(|text| fs::write(&new, text))
        .and_then(|()| fs::rename(&new, &file));
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written
}

/// Drops all but the last [`KEPT`] rows of each command line, and all but
/// the [`LINES`] command lines run last.
fn keep(rows: &mut Vec<Row>) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut kept: Vec<Row> = Vec::with_capacity(rows.len());
    for row in rows.drain(..).rev() {
        let known = seen.len();
        match seen.get_mut(&row.key) {
            Some(n) if *n < KEPT => *n += 1,
            None if known < LINES => {
                seen.insert(row.key.clone(), 1);
            }
            _ => continue,
        }
        kept.push(row);
    }
    kept.reverse();
    *rows = kept;
}

/// What is odd about `row`, with the numbers it was compared with, or
/// nothing: more than twice the median of the `earlier` rows of its command
/// line and more than a minute of CPU, or more than half of the machine for
/// over a minute while other runs were at work.
fn odd(row: &Row, earlier: &[Row]) -> Option<String> {
    let cpu = row.cpu_ms?;
    let mut said = Vec::new();
    let mut before: Vec<u64> = earlier
        .iter()
        .filter(|r| r.key == row.key)
        .filter_map(|r| r.cpu_ms)
        .collect();
    if cpu > MINUTE_MS && before.len() >= EARLIER {
        let median = median(&mut before);
        if cpu > median.saturating_mul(2) {
            said.push(format!(
                "took {} of CPU, where the median of its {} earlier runs is {}",
                seconds(cpu),
                before.len(),
                seconds(median)
            ));
        }
    }
    if row.others > 0 && row.wall_ms > MINUTE_MS {
        let half = row.wall_ms.saturating_mul(u64::from(row.cores)) / 2;
        if cpu > half {
            said.push(format!(
                "used {}% of the machine for {} while {} other {} at work (its share: {} of {} cores)",
                row.percent().unwrap_or_default(),
                seconds(row.wall_ms),
                row.others,
                if row.others == 1 { "run was" } else { "runs were" },
                row.jobs,
                row.cores
            ));
        }
    }
    (!said.is_empty()).then(|| format!("`{}` {}", line(&row.command), said.join(", and ")))
}

/// The middle of `values`, or the mean of the two in the middle; 0 of none.
fn median(values: &mut [u64]) -> u64 {
    values.sort_unstable();
    let half = values.len() / 2;
    match values.get(half) {
        None => 0,
        Some(&high) if values.len() % 2 == 1 => high,
        Some(&high) => high.midpoint(values[half - 1]),
    }
}

/// `ms` in seconds, with a tenth.
fn seconds(ms: u64) -> String {
    let tenths = ms.saturating_add(50) / 100;
    format!("{}.{} s", tenths / 10, tenths % 10)
}

/// `command` on one line, cut where it is long.
fn line(command: &str) -> String {
    const LONG: usize = 160;
    let mut text: String = command
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(LONG)
        .collect();
    if command.chars().nth(LONG).is_some() {
        text.push('…');
    }
    text
}

/// `run --report` in the project `root`, or in none.
pub fn report(root: Option<&Path>) -> String {
    let Some(store) = root.and_then(store) else {
        return "no row: this folder is in no project with a journal\n".to_owned();
    };
    table(read(&store), &store.dir().join(ROWS))
}

/// The rows of `file` by the CPU they took, biggest first, at most
/// [`SHOWN`], then how many aren't there and why.
fn table(rows: Vec<Row>, file: &Path) -> String {
    let all = rows.len();
    let mut rows: Vec<(u64, Row)> = rows
        .into_iter()
        .filter_map(|r| r.cpu_ms.map(|cpu| (cpu, r)))
        .collect();
    rows.sort_by_key(|(cpu, _)| std::cmp::Reverse(*cpu));
    let mut text = String::new();
    if all == 0 {
        text.push_str("no command has run under `shuyi-crew run` yet\n");
    }
    if !rows.is_empty() {
        text.push_str("       CPU       wall  machine  share  key           command\n");
    }
    for (cpu, row) in rows.iter().take(SHOWN) {
        let used = row.percent().map_or_else(String::new, |p| format!("{p}%"));
        let share = format!("{}/{}", row.jobs, row.cores);
        let _ = writeln!(
            text,
            "{:>10} {:>10} {used:>8} {share:>6}  {:<12}  {}",
            seconds(*cpu),
            seconds(row.wall_ms),
            row.key,
            line(&row.command)
        );
    }
    if rows.len() > SHOWN {
        let more = rows.len() - SHOWN;
        let _ = writeln!(text, "{more} smaller not shown: {}", file.display());
    }
    if all > rows.len() {
        let unmeasured = all - rows.len();
        let _ = writeln!(text, "{unmeasured} left out: their CPU wasn't measured");
    }
    text
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn row(command: &str, cpu_secs: u64) -> Row {
        Row {
            key: command.chars().take(5).collect(),
            command: command.to_owned(),
            cpu_ms: Some(cpu_secs * 1000),
            wall_ms: 30_000,
            jobs: 4,
            cores: 16,
            others: 0,
            at: 0,
        }
    }

    fn rows(command: &str, cpu_secs: &[u64]) -> Vec<Row> {
        cpu_secs.iter().map(|&s| row(command, s)).collect()
    }

    #[test]
    fn three_times_the_median_is_said_with_its_numbers() {
        let earlier = rows("t", &[50, 40, 60, 50, 900]);
        assert_eq!(
            odd(&row("t", 150), &earlier).as_deref(),
            Some("`t` took 150.0 s of CPU, where the median of its 5 earlier runs is 50.0 s")
        );
        assert_eq!(odd(&row("t", 50), &earlier), None);
    }

    #[test]
    fn twice_the_median_is_not_odd_and_just_past_it_is() {
        // The mean of the two in the middle: 50.
        let earlier = rows("t", &[10, 40, 60, 70]);
        assert_eq!(odd(&row("t", 99), &earlier), None);
        assert_eq!(odd(&row("t", 100), &earlier), None);
        assert!(odd(&row("t", 101), &earlier).is_some());
    }

    #[test]
    fn too_few_rows_or_a_small_command_say_nothing() {
        // Those of another command line, and unmeasured ones, don't count.
        let mut earlier = rows("t", &[10, 10, 10]);
        earlier.extend(rows("other", &[10, 10]));
        earlier.push(Row {
            cpu_ms: None,
            ..row("t", 0)
        });
        assert_eq!(odd(&row("t", 500), &earlier), None);
        assert_eq!(odd(&row("t", 60), &rows("t", &[1; 9])), None);
        assert!(odd(&row("t", 61), &rows("t", &[1; 4])).is_some());
        let unmeasured = Row {
            cpu_ms: None,
            ..row("t", 0)
        };
        assert_eq!(odd(&unmeasured, &rows("t", &[1; 9])), None);
    }

    #[test]
    fn more_than_half_of_the_machine_beside_other_runs_is_said() {
        // 100 s on 16 cores are 1,600 s of CPU.
        let big = |cpu, others, wall_ms| Row {
            wall_ms,
            others,
            ..row("t", cpu)
        };
        assert_eq!(
            odd(&big(1200, 3, 100_000), &[]).as_deref(),
            Some(
                "`t` used 75% of the machine for 100.0 s while 3 other runs were at work \
                 (its share: 4 of 16 cores)"
            )
        );
        assert_eq!(odd(&big(800, 3, 100_000), &[]), None);
        assert_eq!(odd(&big(1200, 0, 100_000), &[]), None);
        assert_eq!(odd(&big(900, 3, 60_000), &[]), None);
    }

    #[test]
    fn an_odd_command_is_said_only_once_its_row_is_written() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-effort-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
        let big = Row {
            wall_ms: 100_000,
            others: 3,
            ..row("t", 1200)
        };
        assert!(add(&store, big.clone()).is_some());
        assert_eq!(read(&store), std::slice::from_ref(&big));
        // A folder in its place can be neither read nor replaced.
        fs::remove_file(dir.join(ROWS)).unwrap_or_else(|e| panic!("{e}"));
        fs::create_dir_all(dir.join(ROWS).join("x")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(add(&store, big), None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The exit code is the command's own only if this doesn't panic.
    #[test]
    fn a_closed_standard_error_is_passed_over() {
        let (reader, mut writer) = std::io::pipe().unwrap_or_else(|e| panic!("{e}"));
        drop(reader);
        assert!(writer.write_all(b"x").is_err(), "the pipe is closed");
        say(&mut writer, "odd");
    }

    #[test]
    fn a_row_keeps_no_value_of_a_command_line() {
        for (line, kept) in [
            ("cargo xtask test-touched", "cargo xtask …"),
            ("C:\\bin\\cargo.exe test -p a", "cargo.exe test -p …"),
            ("mysqladmin password hunter", "mysqladmin …"),
            ("login hunter", "login …"),
            ("curl --user me:hunter http://x", "curl --user …"),
            ("mysql -phunter --password=hunter", "mysql -p --password=…"),
            ("env TOKEN=hunter tool hunter", "env …"),
        ] {
            let args: Vec<&str> = line.split(' ').collect();
            assert_eq!(outline(&args), kept);
        }
        assert_eq!(outline(&["sh", "-c", "login hunter"]), "sh -c …");
    }

    #[test]
    fn each_command_line_has_a_key_of_its_own() {
        assert_eq!(key(&["t", "a b"]).len(), 12);
        assert_eq!(key(&["t", "a b"]), key(&["t", "a b"]));
        assert_ne!(key(&["t", "a b"]), key(&["t", "a", "b"]));
        assert_ne!(key(&["t", "-p", "a"]), key(&["t", "-p", "b"]));
    }

    #[test]
    fn the_last_twenty_of_each_line_are_kept_in_order() {
        let mut all = rows("b", &[7]);
        all.extend((0..25).map(|i| row("a", i)));
        keep(&mut all);
        let mut kept = rows("b", &[7]);
        kept.extend((5..25).map(|i| row("a", i)));
        assert_eq!(all, kept);

        let mut many: Vec<Row> = (0..=LINES).map(|i| row(&format!("c{i}"), 1)).collect();
        keep(&mut many);
        assert_eq!(many.len(), LINES);
        assert_eq!(many.first().map(|r| r.command.as_str()), Some("c1"));
    }

    #[test]
    fn the_report_is_biggest_first_and_says_what_it_leaves_out() {
        let mut all = rows("small", &[1]);
        all.extend(rows("big of two\nlines", &[240]));
        all.push(Row {
            cpu_ms: None,
            ..row("unmeasured", 0)
        });
        assert_eq!(
            table(all, Path::new("f")),
            "       CPU       wall  machine  share  key           command\n   \
             240.0 s     30.0 s      50%   4/16  big o         big of two lines\n     \
             1.0 s     30.0 s       0%   4/16  small         small\n\
             1 left out: their CPU wasn't measured\n"
        );
        let shown = table(rows("t", &[1; SHOWN + 2]), Path::new("f"));
        assert!(shown.ends_with("\n2 smaller not shown: f\n"), "{shown}");
        assert!(table(Vec::new(), Path::new("f")).starts_with("no command"));
    }
}
