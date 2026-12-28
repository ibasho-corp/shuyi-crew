//! The charter and the refusal (ticket 3705, `docs/charter.md`): `charter`
//! prints the standing rules and a read id, `journal --compacted` expires
//! a worker's read ids, and each state-changing call quotes a fresh one
//! (`--ack R<n>`) or is refused.
//!
//! The planner's [`ack`](shuyi_crew_plan::ack) decides; this module reads
//! the journal and the charter, journals the read, the use and the
//! compaction, and prints.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use sha2::{Digest as _, Sha256};
use shuyi_crew_plan::{ACK_REFUSED, Accepted, Fact, Refusal, read_number};

use crate::config::{Commands, Config};
use crate::git;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Store, Writer};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew charter [--as <worker>]
                                  print the standing rules, their digest
                                  and a read id R<n> for <worker> (this
                                  branch's name by default)
  shuyi-crew journal --compacted [--as <worker>]
                                  <worker>'s chat was compacted: its read
                                  ids expire (the harness's hook runs it)
  shuyi-crew journal --handoff [--as <worker>]
                                  print <worker>'s handoff block, written
                                  from the journal and the claims, never
                                  the chat, and keep it beside the store
                                  (the PreCompact hook runs it, 0042)
";

/// How a state-changing call names its read id, on `land <item>` and
/// `claim <path>...`.
pub const GATE_HELP: &str = "\
A call that changes state (`land <item>`, `claim <path>...`, a blocking
`problem` and its `--resolve`, a course's calls, the conductor's `groups`) quotes a fresh read id: `--ack R<n> [--as <worker>] [--json]` (docs/charter.md).
";

/// A setting whose number encodes a model assumption, with where it
/// comes from (ticket 3768's provenance rule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// Its value.
    pub value: u32,
    /// Who set it.
    pub set_by: String,
    /// The round that measured it, if one has.
    pub measured: Option<String>,
}

impl Setting {
    /// Its provenance, a phrase.
    pub fn provenance(&self) -> String {
        match &self.measured {
            Some(round) => format!("set by {}, measured by {round}", self.set_by),
            None => format!("set by {}; no round has measured it yet", self.set_by),
        }
    }
}

/// The uses of a read id, as ADR-0187 §4 fixes them; only an eval arm's
/// config changes it ([`uses`]).
pub const READ_ID_USES: u32 = 25;

/// The environment variable naming an eval arm's config (3717, 3768's
/// `off_switch`): a RON file. A project's `shuyi-crew.ron` never sets
/// what it sets.
pub const ARM: &str = "SHUYI_CREW_ARM";

/// An eval arm's config, as far as Shuyi Crew reads it.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Arm {
    /// The uses of a read id in this arm: at least 1, so the check stays.
    #[serde(default)]
    read_id_uses: Option<u32>,
}

/// A read id's uses: [`READ_ID_USES`], or what the eval arm's config
/// that [`ARM`] names sets. An arm may change the number, never remove
/// the check: 0 is refused.
pub fn uses() -> Result<Setting, String> {
    let default = Setting {
        value: READ_ID_USES,
        set_by: "ADR-0187 §4 of Shuyi Engine, carried by ticket 3705".to_owned(),
        measured: None,
    };
    let Some(path) = std::env::var_os(ARM) else {
        return Ok(default);
    };
    let shown = Path::new(&path).display().to_string();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{ARM} ({shown}): {e}"))?;
    let arm: Arm = ron::from_str(&text).map_err(|e| format!("{ARM} ({shown}): {e}"))?;
    match arm.read_id_uses {
        None => Ok(default),
        Some(0) => Err(format!(
            "{ARM} ({shown}): read_id_uses is 0: an arm may change a read id's uses, \
             never remove the check"
        )),
        Some(n) => Ok(Setting {
            value: n,
            set_by: format!("the eval arm's config {shown}"),
            measured: None,
        }),
    }
}

/// The charter's canonical text: lines end in `\n`, without trailing
/// spaces, and no blank line ends it.
pub fn canonical(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        out.push_str(line.trim_end());
        out.push('\n');
    }
    let kept = out.trim_end_matches('\n').len();
    out.truncate(kept);
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// `sha256:<hex>` of `text`.
pub fn digest(text: &str) -> String {
    format!("sha256:{}", digest_hex(&Sha256::digest(text.as_bytes())))
}

/// `bytes` in lowercase hex.
pub fn digest_hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The rules' ids in the charter's text, each once, in order: a list line
/// (`- ` or `* `) whose first thing is a code span (maybe a link's text)
/// is a rule, the span its id.
pub fn rule_ids(text: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) else {
            continue;
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('[').unwrap_or(rest);
        let Some(span) = rest.strip_prefix('`') else {
            continue;
        };
        let Some((id, _)) = span.split_once('`') else {
            continue;
        };
        if !id.is_empty() && !id.contains(char::is_whitespace) && !ids.iter().any(|i| i == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// The charter now: its canonical text and digest, from the project's
/// `charter` command, or empty when it names none.
pub struct Now {
    /// The canonical text.
    pub text: String,
    /// Its digest.
    pub digest: String,
    /// Whether the project names a `charter` command.
    pub named: bool,
}

/// Reads the charter in `root` through `commands.charter`.
pub fn read(root: &Path, commands: &Commands) -> Result<Now, String> {
    let (text, named) = match &commands.charter {
        Some(line) => {
            let command = ProjectCommand::new("commands.charter", line, &[]);
            (canonical(&command.output(root)?), true)
        }
        None => (String::new(), false),
    };
    Ok(Now {
        digest: digest(&text),
        text,
        named,
    })
}

/// A worker's name: what `--as` gave, else this branch's.
pub fn worker(root: &Path, given: Option<&str>) -> Result<String, String> {
    let name = match given {
        Some(name) => name.to_owned(),
        None => git::current_branch(root)?
            .ok_or("HEAD is detached here: name the worker with `--as <worker>`")?,
    };
    let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    if name.is_empty() || !name.chars().all(good) || name.starts_with(['-', '/']) {
        return Err(format!(
            "`{name}` isn't a worker's name: letters, digits, `.`, `_`, `-` and `/`"
        ));
    }
    Ok(name)
}

/// `charter`: prints the rules, then journals a read for `worker` and
/// prints its id.
pub fn charter(root: &Path, config: &Config, given: Option<&str>) -> Result<ExitCode, String> {
    let worker = worker(root, given)?;
    let now = read(root, &config.commands)?;
    let uses = uses()?;
    let read = issue(root, &worker, &now.digest)?;
    if now.named {
        print!("{}", now.text);
    } else {
        eprintln!(
            "shuyi-crew: shuyi-crew.ron names no `commands.charter`: the charter is empty, \
             and a read id still guards each state-changing call"
        );
    }
    println!("---");
    println!(
        "charter  {} ({} rules)",
        now.digest,
        rule_ids(&now.text).len()
    );
    println!(
        "read     {read} for worker {worker}: quote `--ack {read}` on each state-changing call; \
         {} uses ({}); a compaction or a change of the charter expires it",
        uses.value,
        uses.provenance()
    );
    Ok(ExitCode::SUCCESS)
}

/// Journals a read of the charter whose digest is `digest` by `worker`,
/// and returns its read id, `R<n>`.
pub fn issue(root: &Path, worker: &str, digest: &str) -> Result<String, String> {
    let store = Store::open(root)?;
    let event = store.lock()?.append(
        Kind::CharterRead {
            worker: worker.to_owned(),
            digest: digest.to_owned(),
        },
        &Writer::here(root),
    )?;
    Ok(read_id(&event))
}

/// `journal --compacted`: `worker`'s read ids expire.
pub fn compacted(root: &Path, given: Option<&str>) -> Result<ExitCode, String> {
    let worker = worker(root, given)?;
    let event = crate::rehydrate::compacted(root, &worker)?;
    println!("{}", event.id);
    Ok(ExitCode::SUCCESS)
}

/// `R<n>` of the read `event`, `E<n>`.
fn read_id(event: &Event) -> String {
    format!("R{}", event.id.trim_start_matches('E'))
}

/// An event's number.
fn number(event: &Event) -> u64 {
    event.id.trim_start_matches('E').parse().unwrap_or(0)
}

/// The flags of a state-changing call.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Gate {
    /// `--as <worker>`.
    pub worker: Option<String>,
    /// `--ack R<n>`, as given.
    pub ack: Option<String>,
    /// `--json`: the refusal as JSON.
    pub json: bool,
}

/// Whether `words` are a state-changing call: `land <item>` (not `land
/// --break` nor `land --detached <item>`), `agree` (ticket 3730), or
/// `claim <path>...` (not `claim --staged`, git's guard, which takes no
/// read id). Only those two exact forms are exempt: a
/// `--staged` or `--break` after a path or an item is still gated.
pub fn gated(words: &[&str]) -> bool {
    match words {
        // `claim --check` claims nothing, so it quotes no read id (ticket
        // 0044).
        // `land --detached` only reads a detached landing (ticket 0142).
        ["land", "--break" | "--detached", ..] | ["claim", "--staged" | "--check", ..] => false,
        ["land" | "claim", rest @ ..] => !rest.is_empty(),
        // An agreement changes the plan's ownership (ticket 3730); `say`,
        // `reply` and `post` change no item, and quote none.
        // A pause and its end are the user's word (ticket 0130).
        ["agree", ..] | ["journal", "pause" | "resume", ..] => true,
        _ => false,
    }
}

/// Takes the gate's flags out of `words`, wherever they are.
pub fn take<'a>(words: &[&'a str]) -> Result<(Vec<&'a str>, Gate), String> {
    let mut gate = Gate::default();
    let mut rest = Vec::new();
    let mut words = words.iter();
    while let Some(&word) = words.next() {
        match word {
            "--as" | "--ack" => {
                let Some(&value) = words.next() else {
                    return Err(format!("`{word}` takes a value"));
                };
                let slot = if word == "--as" {
                    &mut gate.worker
                } else {
                    &mut gate.ack
                };
                if slot.replace(value.to_owned()).is_some() {
                    return Err(format!("`{word}` is given twice"));
                }
            }
            "--json" => gate.json = true,
            _ => rest.push(word),
        }
    }
    Ok((rest, gate))
}

/// Checks `gate` for `call` in `root`: on a fresh read id, journals its
/// use and prints the uses left; otherwise prints the refusal and returns
/// its exit code.
pub fn check(root: &Path, config: &Config, gate: &Gate, call: &str) -> Result<(), ExitCode> {
    match verdict(root, config, gate, call) {
        Ok(Ok(accepted)) => {
            eprintln!(
                "shuyi-crew: R{}: {} of {} left",
                accepted.read, accepted.left, accepted.uses
            );
            Ok(())
        }
        Ok(Err(refusal)) => {
            if gate.json {
                let value = serde_json::json!({
                    "error": ACK_REFUSED,
                    "cause": refusal.cause(),
                    "message": refusal.message_as(gate.worker.as_deref()),
                });
                println!("{value}");
            } else {
                eprintln!(
                    "shuyi-crew: {ACK_REFUSED}: {}",
                    refusal.message_as(gate.worker.as_deref())
                );
            }
            // A refused --ack is a refusal (ticket 0029): its own code.
            Err(ExitCode::from(crate::refusal::CODE))
        }
        Err(e) => {
            eprintln!("shuyi-crew: {e}");
            Err(ExitCode::FAILURE)
        }
    }
}

/// The planner's verdict on `gate`, the use journaled when accepted.
fn verdict(
    root: &Path,
    config: &Config,
    gate: &Gate,
    call: &str,
) -> Result<Result<Accepted, Refusal>, String> {
    let worker = worker(root, gate.worker.as_deref())?;
    let quoted = match gate.ack.as_deref() {
        None => None,
        Some(text) => Some(
            read_number(text)
                .ok_or_else(|| format!("`--ack {text}` isn't a read id: R and a number"))?,
        ),
    };
    if quoted.is_none() {
        return Ok(Err(Refusal::Missing));
    }
    let now = read(root, &config.commands)?;
    let uses = uses()?;
    let store = Store::open(root)?;
    let lock = store.lock()?;
    let events = lock.events()?;
    let facts: Vec<Fact<'_>> = events.iter().filter_map(fact).collect();
    let verdict = shuyi_crew_plan::ack(&facts, quoted, &worker, &now.digest, uses.value);
    if let Ok(accepted) = &verdict {
        lock.append(
            Kind::Ack {
                worker,
                read: format!("R{}", accepted.read),
                call: call.to_owned(),
            },
            &Writer::here(root),
        )?;
    }
    Ok(verdict)
}

/// What `event` says about read ids, if anything.
fn fact(event: &Event) -> Option<Fact<'_>> {
    let n = number(event);
    match &event.kind {
        Kind::CharterRead { worker, digest } => Some(Fact::Read { n, worker, digest }),
        Kind::Compacted { worker } => Some(Fact::Compacted { n, worker }),
        Kind::Ack { read, .. } => read_number(read).map(|read| Fact::Ack { n, read }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_canonical_text_drops_trailing_spaces_and_carriage_returns() {
        assert_eq!(canonical("a  \r\nb\r\n\r\n\n"), "a\nb\n");
        assert_eq!(canonical(""), "");
        assert_eq!(canonical("\n\n"), "");
        assert_eq!(digest(&canonical("a\r\n")), digest("a\n"));
        assert_eq!(
            digest(""),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn a_rule_is_a_list_line_led_by_its_id() {
        let text = "# Standing rules\n\n\
            - [`D-2026-10-14.1`](decisions.md#x): The engine serves the game first.\n\
            - `D-2026-10-14.2` The MVP is parity.\n\
            * [`D-2026-10-14.1`](decisions.md#x): listed again, under another topic\n\
            - a line with `code` later\n\
            - `` empty\n\
            Text `D-1` not a list line\n";
        assert_eq!(rule_ids(text), ["D-2026-10-14.1", "D-2026-10-14.2"]);
    }

    #[test]
    fn the_gate_takes_its_flags_from_anywhere() {
        let words = ["land", "--ack", "R3", "0001", "--as", "w1", "--json"];
        let (rest, gate) = take(&words).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(rest, ["land", "0001"]);
        assert_eq!(
            gate,
            Gate {
                worker: Some("w1".to_owned()),
                ack: Some("R3".to_owned()),
                json: true
            }
        );
        assert!(take(&["land", "0001", "--ack"]).is_err());
        assert!(take(&["land", "--ack", "R1", "--ack", "R2"]).is_err());
    }

    #[test]
    fn land_and_claim_of_paths_are_gated_the_guard_and_the_break_are_not() {
        assert!(gated(&["land", "0001"]));
        assert!(gated(&["claim", "a.txt"]));
        // Only the exact guard is exempt: paths around `--staged` are gated.
        assert!(gated(&["claim", "a.txt", "--staged"]));
        assert!(gated(&["land", "0001", "--break"]));
        assert!(!gated(&["claim", "--staged"]));
        assert!(!gated(&["land", "--break"]));
        assert!(!gated(&["land"]));
        assert!(!gated(&["plan", "--json"]));
        assert!(gated(&["journal", "pause", "0001"]));
        assert!(gated(&["journal", "resume", "0001"]));
        assert!(!gated(&["journal", "ask", "0001"]));
    }
}
