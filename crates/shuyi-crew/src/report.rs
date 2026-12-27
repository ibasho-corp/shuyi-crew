//! `shuyi-crew report`: checks a worker's report on its item
//! (`work-report/v1`, at most 4,096 bytes) and computes what code can
//! compute (ticket 3708): the paths the item's branch changed, from git,
//! against the `main` it lands on, and how many fall outside the item's
//! predicted footprint, through the project's commands. The worker's own
//! list of paths is kept apart, and a mismatch is recorded.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use serde::{Deserialize, Serialize};
use shuyi_crew::answers::{self, Footprint};
use shuyi_crew::secret;
use shuyi_crew_plan::{PATH, Target, glob_matches};

use crate::claim;
use crate::config::Config;
use crate::git;
use crate::run::{ProjectCommand, check_id};
use crate::store::{Event, Kind, Store, Writer, open_starts, start_item};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew report <item> [--file <json>] [--agents <n>] [--branch <b>]
                                  check a worker's report (work-report/v1, at
                                  most 4096 bytes; without --file, the one in
                                  <git common dir>/shuyi-crew/reports/, named
                                  <branch>.json) and journal it with the
                                  paths its branch (this one, or <b>) changed
                                  against the main it lands on, and how many
                                  fall outside the predicted footprint; its
                                  text names what is broken, never a secret
                                  value or a file's contents
";

/// The most bytes of a work report.
pub const REPORT_BYTES: usize = 4096;

/// A work report's tag.
pub const SCHEMA: &str = "shuyi-crew/work-report/v1";

/// The name a worker's report had at its worktree's root, where a brief
/// before ticket 0137 put it: every such run writes one, so the watcher
/// reads no overlap in it, and `land`, refusing it there, says where it
/// belongs.
pub const WORK_REPORT: &str = "work-report.json";

/// How many paths outside the footprint the event names.
const FIRST: usize = 5;

/// A worker's report, as `schemas/work-report.v1.json` has it: it opens
/// with what failed or was skipped, what is unverified, and what changed
/// outside the ticket's Scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkReport {
    /// [`SCHEMA`].
    pub schema: String,
    /// The item.
    pub item: String,
    /// What failed.
    pub failed: Vec<String>,
    /// What was skipped.
    pub skipped: Vec<String>,
    /// What is unverified.
    pub unverified: Vec<String>,
    /// What changed outside the ticket's Scope.
    pub outside_scope: Vec<String>,
    /// The resources changed.
    pub changed: Vec<String>,
    /// Each acceptance line's result and its evidence.
    pub acceptance: Vec<Acceptance>,
    /// New questions.
    pub questions: Vec<String>,
    /// Items proposed, never started: each ticket the worker wrote, its id
    /// first, which joins the course once the item lands ([`crate::grown`]).
    pub proposed: Vec<String>,
    /// The paths the worker says it changed, if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<Vec<String>>,
    /// The sub-agents it used.
    pub subagents: Subagents,
    /// The problem events it wrote.
    pub problems: Vec<String>,
}

/// An acceptance line's result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    /// The line.
    pub line: String,
    /// `pass`, `fail` or `unchecked`.
    pub result: String,
    /// The evidence, if any.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// The sub-agents a worker used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subagents {
    /// How many it started in all.
    pub total: u32,
    /// The most running at once: the ceiling is on this one.
    pub most_at_once: u32,
}

/// `report`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    item: String,
    /// `None` for the branch's own ([`Store::report_file`]).
    file: Option<String>,
    agents: Option<u32>,
    branch: Option<String>,
}

/// `words` as `report`'s arguments: `None` when they are another
/// subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["report", item, flags @ ..] = words else {
        return match words {
            ["report"] => Some(Err("`report` takes an item".to_owned())),
            _ => None,
        };
    };
    Some(flags_of(item, flags))
}

fn flags_of(item: &str, mut flags: &[&str]) -> Result<Args, String> {
    check_id(item)?;
    let (mut file, mut agents, mut branch) = (None, None, None);
    loop {
        flags = match flags {
            [] => break,
            ["--file", f, rest @ ..] => {
                file = Some((*f).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] => {
                agents =
                    Some(n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            ["--branch", b, rest @ ..] => {
                branch = Some((*b).to_owned());
                rest
            }
            [other, ..] => return Err(format!("`report` doesn't take `{other}`")),
        };
    }
    Ok(Args {
        item: item.to_owned(),
        file,
        agents,
        branch,
    })
}

/// The report in `bytes`, checked: within [`REPORT_BYTES`], `work-report/v1`
/// and of `item`.
pub fn check(bytes: &[u8], item: &str) -> Result<WorkReport, String> {
    if bytes.len() > REPORT_BYTES {
        return Err(format!(
            "a work report is at most {REPORT_BYTES} bytes; this one is {}: give the long \
             parts as refs (a file in the store, a journal event), nothing is cut",
            bytes.len()
        ));
    }
    let report: WorkReport = serde_json::from_slice(bytes)
        .map_err(|e| format!("the report isn't {SCHEMA} (schemas/work-report.v1.json): {e}"))?;
    // Each of its texts, before anything is written (0028): what it
    // keeps is the normal form of these, so nothing else gets through.
    let value = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    no_credential(&value, "")?;
    if report.schema != SCHEMA {
        return Err(format!(
            "the report's schema is `{}`, not `{SCHEMA}`",
            report.schema
        ));
    }
    if report.item != item {
        return Err(format!("the report is of `{}`, not `{item}`", report.item));
    }
    for a in &report.acceptance {
        if !["pass", "fail", "unchecked"].contains(&a.result.as_str()) {
            return Err(format!(
                "acceptance result `{}` isn't pass, fail or unchecked",
                a.result
            ));
        }
    }
    Ok(report)
}

/// Refuses a credential in any text of `value`, naming its field as a
/// path from the report's root (`acceptance[0].line`).
fn no_credential(value: &serde_json::Value, at: &str) -> Result<(), String> {
    use serde_json::Value;
    match value {
        Value::String(s) => secret::refuse(&format!("the report's `{at}`"), s),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .try_for_each(|(i, v)| no_credential(v, &format!("{at}[{i}]"))),
        Value::Object(o) => o.iter().try_for_each(|(k, v)| {
            let at = if at.is_empty() {
                k.clone()
            } else {
                format!("{at}.{k}")
            };
            no_credential(v, &at)
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

/// The `main` an item lands on, as `land` rebases on it
/// (`docs/land.md`, step 2): `origin/<main>` as last fetched for a pull
/// request, the local `<main>` for a local landing, which needs no remote.
pub fn target(config: &Config) -> String {
    match config.land.to {
        Target::PullRequest => format!("origin/{}", config.land.main),
        Target::LocalMain => config.land.main.clone(),
    }
}

/// The paths `rev` changed since its merge base with `target`: each path
/// of a rename, both its old and its new one (`--no-renames`). From the
/// merge base with the current `main`, an item that landed mid-run and was
/// merged into the branch isn't counted as this one's.
pub fn changed(root: &Path, target: &str, rev: &str) -> Result<Vec<String>, String> {
    let range = format!("{target}...{rev}");
    let out = git::run(root, &["diff", "--no-renames", "--name-only", &range, "--"])?;
    if !out.status.success() {
        return Err(format!(
            "`git diff --no-renames --name-only {range}` failed: {}",
            git::reason(&out)
        ));
    }
    let mut paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Whether a footprint's `pattern` (a file, a folder ending `/`, or a
/// glob) names `path`.
pub fn covers(pattern: &str, path: &str) -> bool {
    pattern == path
        || (pattern.ends_with('/') && path.starts_with(pattern))
        || (pattern.contains('*') && glob_matches(pattern, path))
}

/// Whether `path` is in the footprint: one of its paths (a file, a folder
/// ending `/`, or a glob), or a path a resource of it covers, as the
/// project's `resources` command lists it (`listed`).
fn inside(path: &str, footprint: &Footprint, listed: &BTreeSet<String>) -> bool {
    footprint.paths.iter().any(|p| covers(&p.path, path))
        || footprint.resources.iter().any(|r| listed.contains(&r.id))
}

/// The report's bytes: `--file`'s, or those of the branch's own file in
/// the store (ticket 0137).
fn read(root: &Path, args: &Args) -> Result<Vec<u8>, String> {
    if let Some(file) = &args.file {
        return std::fs::read(file).map_err(|e| format!("{file}: {e}"));
    }
    let branch = match &args.branch {
        Some(b) => b.clone(),
        None => git::branch(root)?,
    };
    let path = Store::open(root)?.report_file(&branch);
    std::fs::read(&path).map_err(|e| {
        let path = path.to_string_lossy().replace('\\', "/");
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("no report at `{path}`: write it there, or name its file with --file <json>")
        } else {
            format!("{path}: {e}")
        }
    })
}

/// Runs `report` in the worktree `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let bytes = read(root, args)?;
    let report = check(&bytes, &args.item)?;
    let rev = match &args.branch {
        Some(b) => format!("refs/heads/{b}"),
        None => "HEAD".to_owned(),
    };
    let paths = changed(root, &target(config), &rev)?;

    let command = ProjectCommand::new(
        "commands.footprint",
        &config.commands.footprint,
        &[("{id}", &args.item)],
    );
    let footprint: Footprint = answers::read(&command.json(root)?)
        .map_err(|e| format!("{} printed a footprint that isn't v1: {e}", command.name()))?;
    let outside: Vec<&String> = paths
        .iter()
        .filter(|p| {
            let listed = resources_of(root, config, p).unwrap_or_default();
            !inside(p, &footprint, &listed)
        })
        .collect();

    let (unlisted, unchanged) = match &report.footprint {
        Some(given) => {
            let given: BTreeSet<&str> = given.iter().map(String::as_str).collect();
            let actual: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
            let unlisted = actual.difference(&given).count();
            let unchanged = given.difference(&actual).count();
            (Some(count(unlisted)), Some(count(unchanged)))
        }
        None => (None, None),
    };
    let most = report.subagents.most_at_once;
    let overrun = args
        .agents
        .and_then(|n| most.checked_sub(n - 1))
        .filter(|&over| over > 0);

    let store = Store::open(root)?;
    let writer = Writer::here(root);
    let normal = serde_json::to_vec(&report).map_err(|e| e.to_string())?;
    let report_ref = store.put(&normal)?;
    let paths_ref = store.put((paths.join("\n") + "\n").as_bytes())?;
    let lock = store.lock()?;
    let events = lock.events()?;
    let start = start_of(&events, &args.item, args.branch.as_deref(), &writer)?;
    let event = lock.append(
        Kind::Report {
            item: args.item.clone(),
            start,
            report: report_ref,
            paths: paths_ref.clone(),
            changed: count(paths.len()),
            outside: count(outside.len()),
            first: outside.iter().take(FIRST).map(|p| (*p).clone()).collect(),
            unlisted,
            unchanged,
            most_at_once: most,
            overrun,
        },
        &writer,
    )?;
    println!(
        "{}  {} paths changed against {} ({paths_ref}); {} outside the footprint",
        event.id,
        paths.len(),
        target(config),
        outside.len()
    );
    for p in outside.iter().take(FIRST) {
        println!("  outside  {p}");
    }
    if let (Some(a), Some(b)) = (unlisted, unchanged)
        && a + b > 0
    {
        println!(
            "  mismatch  the worker's list leaves out {a} changed paths and names {b} unchanged"
        );
    }
    if let Some(over) = overrun {
        println!("  overrun  {most} sub-agents at once, {over} over the item's agents less one");
    }
    Ok(ExitCode::SUCCESS)
}

/// The resources the project's `resources` command lists for `path`; none
/// when it names no command.
fn resources_of(root: &Path, config: &Config, path: &str) -> Result<BTreeSet<String>, String> {
    let Some(line) = &config.commands.resources else {
        return Ok(BTreeSet::new());
    };
    let command = ProjectCommand::new("commands.resources", line, &[]);
    let json = command.json_with(root, Some(&format!("{path}\n")))?;
    let wanted = claim::wanted(&[], Some(json))?;
    Ok(wanted
        .into_iter()
        .filter(|w| !w.resource.starts_with(PATH) && w.paths.iter().any(|p| p == path))
        .map(|w| w.resource)
        .collect())
}

/// The start of `item`'s run the report is keyed to: its open start on
/// `branch` (this branch by default), else its last start.
fn start_of(
    events: &[Event],
    item: &str,
    branch: Option<&str>,
    writer: &Writer,
) -> Result<String, String> {
    let on = branch.or(writer.branch.as_deref());
    let of_item = |s: &&Event| start_item(s).map(String::as_str) == Some(item);
    open_starts(events)
        .into_iter()
        .filter(of_item)
        .find(|s| s.branch.as_deref() == on)
        .or_else(|| events.iter().rfind(|s| of_item(s)))
        .map(|s| s.id.clone())
        .ok_or_else(|| format!("`{item}` has no start: a report is of a run"))
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> serde_json::Value {
        serde_json::json!({
            "schema": SCHEMA,
            "item": "0001",
            "failed": [],
            "skipped": ["the slow test"],
            "unverified": [],
            "outside_scope": [],
            "changed": ["rules"],
            "acceptance": [{"line": "it works", "result": "pass", "ref": "test a"}],
            "questions": [],
            "proposed": [],
            "subagents": {"total": 2, "most_at_once": 1},
            "problems": []
        })
    }

    #[test]
    fn a_report_over_its_bytes_or_off_its_schema_is_refused() {
        let ok = serde_json::to_vec(&report()).unwrap_or_default();
        assert!(check(&ok, "0001").is_ok());
        assert!(check(&ok, "0002").is_err());
        let mut long = report();
        long["skipped"] = serde_json::json!(["x".repeat(REPORT_BYTES)]);
        let bytes = serde_json::to_vec(&long).unwrap_or_default();
        let err = check(&bytes, "0001").err().unwrap_or_default();
        assert!(
            err.contains("at most 4096 bytes") && err.contains(&bytes.len().to_string()),
            "{err}"
        );
        let mut extra = report();
        extra["notes"] = serde_json::json!("free text");
        let bytes = serde_json::to_vec(&extra).unwrap_or_default();
        assert!(check(&bytes, "0001").is_err());
        let mut bad = report();
        bad["acceptance"][0]["result"] = serde_json::json!("probably");
        let bytes = serde_json::to_vec(&bad).unwrap_or_default();
        assert!(check(&bytes, "0001").is_err());
    }

    #[test]
    fn the_schema_file_names_every_field_in_order() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../schemas/work-report.v1.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let required: Vec<&str> = schema["required"]
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str()).collect());
        let value = serde_json::to_value(
            check(&serde_json::to_vec(&report()).unwrap_or_default(), "0001")
                .unwrap_or_else(|e| panic!("{e}")),
        )
        .unwrap_or_default();
        let mut fields: Vec<&str> = value
            .as_object()
            .map_or_else(Vec::new, |o| o.keys().map(String::as_str).collect());
        let mut want = required.clone();
        fields.sort_unstable();
        want.sort_unstable();
        assert_eq!(fields, want);
        // It opens with what failed or was skipped, then what is
        // unverified, then what changed outside the Scope.
        assert_eq!(
            &required[2..6],
            ["failed", "skipped", "unverified", "outside_scope"]
        );
    }

    #[test]
    fn a_path_is_inside_by_file_folder_glob_or_resource() {
        let fp: Footprint = answers::read(&serde_json::json!({
            "paths": [
                {"path": "a.rs", "planned": false, "reasons": []},
                {"path": "docs/", "planned": false, "reasons": []},
                {"path": "src/*/mod.rs", "planned": false, "reasons": []}
            ],
            "resources": [{"id": "rules", "kind": "Exclusive", "reasons": []}]
        }))
        .unwrap_or_else(|e| panic!("{e}"));
        let none = BTreeSet::new();
        assert!(inside("a.rs", &fp, &none));
        assert!(inside("docs/x/y.md", &fp, &none));
        assert!(inside("src/k/mod.rs", &fp, &none));
        assert!(!inside("src/k/lib.rs", &fp, &none));
        assert!(inside(
            "rules.txt",
            &fp,
            &BTreeSet::from(["rules".to_owned()])
        ));
    }
}
