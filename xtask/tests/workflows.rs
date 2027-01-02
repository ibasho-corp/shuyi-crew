//! No workflow run on `main` can be cancelled in progress (ticket 0068).
//!
//! On 2026-12-16 merges to `main` came faster than a CI run takes, each
//! cancelled the run before it, and `main` was red for over an hour with
//! no finished run to show it. Cancelling a superseded run is right on a
//! pull request, where only the head matters; on `main` each merge is its
//! own result. So a workflow that any event other than a pull request
//! starts (a push, a schedule, a manual run: each can run on `main`) sets
//! every `cancel-in-progress` to `false` or to [`PR_ONLY`], which cancels
//! a pull request's runs alone.
//!
//! The workflows are read as text, by indentation, since xtask has no YAML
//! parser: the `on:` block's events, and every `cancel-in-progress:` line
//! (the workflow's `concurrency` and each job's).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// The one `cancel-in-progress` other than `false` a workflow that runs on
/// `main` may set.
const PR_ONLY: &str = "${{ github.event_name == 'pull_request' }}";

/// The events that start a run on a pull request alone.
const PR_EVENTS: &[&str] = &["pull_request", "pull_request_target"];

/// A line's indentation, in spaces.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A line without its comment (a `#` at its start or after a space) and
/// trailing blanks. Good enough for the keys and values read here.
fn strip_comment(line: &str) -> &str {
    let cut = line
        .match_indices('#')
        .find(|&(i, _)| i == 0 || line[..i].ends_with(' '))
        .map_or(line.len(), |(i, _)| i);
    line[..cut].trim_end()
}

/// The events of the workflow's top-level `on:`, in its three forms:
/// `on: push`, `on: [push, pull_request]`, or a block of keys.
fn events(text: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = text.lines().map(strip_comment).collect();
    let start = lines
        .iter()
        .position(|l| indent(l) == 0 && (l.starts_with("on:") || l.starts_with("\"on\":")))
        .ok_or("no top-level `on:`")?;
    let rest = lines[start].split_once(':').map_or("", |(_, v)| v).trim();
    if !rest.is_empty() {
        let list = rest.trim_start_matches('[').trim_end_matches(']');
        return Ok(list
            .split(',')
            .map(|e| e.trim().trim_matches(['"', '\'']).to_owned())
            .filter(|e| !e.is_empty())
            .collect());
    }
    let mut found = Vec::new();
    let mut child = None;
    for line in &lines[start + 1..] {
        if line.trim().is_empty() {
            continue;
        }
        let depth = indent(line);
        if depth == 0 {
            break;
        }
        let depth = *child.get_or_insert(depth);
        if indent(line) == depth {
            let key = line.trim().split(':').next().unwrap_or("");
            found.push(key.trim_matches(['"', '\'']).to_owned());
        }
    }
    if found.is_empty() {
        return Err("an empty `on:`".to_owned());
    }
    Ok(found)
}

/// Why a workflow lets a run on `main` be cancelled in progress, or `None`
/// when it doesn't.
fn cancellable_on_main(text: &str) -> Result<Option<String>, String> {
    let events = events(text)?;
    let on_main: Vec<&str> = events
        .iter()
        .map(String::as_str)
        .filter(|e| !PR_EVENTS.contains(e))
        .collect();
    if on_main.is_empty() {
        return Ok(None);
    }
    for (n, line) in text.lines().enumerate() {
        let line = strip_comment(line).trim();
        let Some(value) = line.strip_prefix("cancel-in-progress:") else {
            continue;
        };
        let value = value.trim();
        if value != "false" && value != PR_ONLY {
            return Ok(Some(format!(
                "line {}: `cancel-in-progress: {value}`, and it runs on {}, which can be `main`; \
                 set `false` or `{PR_ONLY}`",
                n + 1,
                on_main.join(", ")
            )));
        }
    }
    Ok(None)
}

fn check(text: &str) -> Option<String> {
    cancellable_on_main(text).unwrap_or_else(|e| panic!("can't read the workflow: {e}"))
}

#[test]
fn no_workflow_of_this_repository_cancels_a_run_on_main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
    let mut read = 0;
    for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("yml" | "yaml")
        ) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let why = cancellable_on_main(&text)
            .unwrap_or_else(|e| panic!("{}: can't read it: {e}", path.display()));
        assert_eq!(why, None, "{}", path.display());
        read += 1;
    }
    assert!(read >= 2, "only {read} workflows read in {}", dir.display());
}

#[test]
fn a_run_cancelled_on_a_push_to_main_fails() {
    let ci = "\
on:
  pull_request:
  push:
    branches: [main]

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true
";
    let why = check(ci).unwrap_or_else(|| panic!("passed"));
    assert!(why.contains("line 8"), "{why}");
    assert!(why.contains("push"), "{why}");
}

#[test]
fn a_job_cancelled_on_a_schedule_fails() {
    let nightly = "\
on:
  schedule:
    - cron: \"17 4 * * *\"  # every night
jobs:
  engine:
    concurrency:
      group: nightly
      cancel-in-progress: ${{ true }}
";
    let why = check(nightly).unwrap_or_else(|| panic!("passed"));
    assert!(why.contains("schedule"), "{why}");
}

#[test]
fn the_inline_forms_of_on_are_read() {
    let cancels = "concurrency:\n  group: x\n  cancel-in-progress: true\n";
    assert!(check(&format!("on: push\n{cancels}")).is_some());
    assert!(check(&format!("on: [pull_request, push]\n{cancels}")).is_some());
    assert_eq!(check(&format!("on: [pull_request]\n{cancels}")), None);
}

#[test]
fn a_run_cancelled_on_a_pull_request_alone_passes() {
    let ci = "\
on:
  pull_request:
  push:
    branches: [main]

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
";
    assert_eq!(check(ci), None);
    assert_eq!(check(&ci.replace(PR_ONLY, "false")), None);
    assert_eq!(
        check(&ci.replace(
            "  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n",
            ""
        )),
        None
    );
}

#[test]
fn a_workflow_on_pull_requests_alone_may_cancel() {
    let pr = "\
on:
  pull_request:
    paths: [src/**]
concurrency:
  group: pr-${{ github.ref }}
  cancel-in-progress: true
";
    assert_eq!(check(pr), None);
}

/// The `debug` value under the table `header` of a `Cargo.toml`, read as
/// text as the workflows are.
fn debug_of<'a>(text: &'a str, header: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines().map(|l| strip_comment(l).trim()) {
        if line.starts_with('[') {
            inside = line == header;
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "debug"
        {
            return Some(value.trim());
        }
    }
    None
}

/// Every worktree links a program for each test file and one for each
/// binary; with full debug information they are nearly three times the
/// size (ticket 0233). Less than line tables would take the file and line
/// from a backtrace.
#[test]
fn a_dev_build_keeps_its_own_line_tables_and_no_more() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for (header, debug) in [
        ("[profile.dev]", "\"line-tables-only\""),
        ("[profile.dev.package.\"*\"]", "false"),
    ] {
        assert_eq!(
            debug_of(&text, header),
            Some(debug),
            "`debug` under `{header}` in {}",
            path.display()
        );
    }
}

#[test]
fn a_debug_setting_of_another_profile_is_not_the_dev_one() {
    let dev = |text| debug_of(text, "[profile.dev]");
    assert_eq!(dev("[profile.dev]\nopt-level = 0\n"), None);
    assert_eq!(dev("[profile.release]\ndebug = 1\n"), None);
    assert_eq!(dev("[profile.dev]\ndebug = 1 # why\n[lib]\n"), Some("1"));
}

/// The jobs of a workflow, by their ids.
fn jobs(text: &str) -> BTreeSet<String> {
    let lines = text.lines().map(strip_comment);
    let lines = lines.skip_while(|line| line.trim_end() != "jobs:").skip(1);
    lines
        .take_while(|line| line.trim().is_empty() || indent(line) > 0)
        .filter(|line| indent(line) == 2)
        .filter_map(|line| line.trim().strip_suffix(':').map(str::to_owned))
        .collect()
}

/// What `shuyi-crew gates` lists here stands for CI (ticket 0275): each of its
/// jobs has a check, which runs before a push or says why only CI runs it, and
/// no check names a job that is gone.
#[test]
fn each_job_of_ci_has_its_check_before_a_push() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let read =
        |path: &str| fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let gates = shuyi_crew::gates::of_project(&read("shuyi-crew.ron"));
    let gates = match gates {
        Ok(Some(gates)) => gates,
        other => panic!("shuyi-crew.ron has no `gates` that reads: {other:?}"),
    };
    let checked: BTreeSet<String> = gates.list.iter().filter_map(|c| c.job.clone()).collect();
    let jobs = jobs(&read(".github/workflows/ci.yml"));
    assert!(jobs.len() > 5, "{jobs:?}");
    assert_eq!(
        checked, jobs,
        "left: the jobs `gates.list` of shuyi-crew.ron names; right: ci.yml's. Give a new job its \
         check, or one with `ci_only` (docs/gates.md)"
    );
}

#[test]
fn the_jobs_of_a_workflow_are_its_second_level_alone() {
    let text = "on:\n  push:\njobs:\n  # a note:\n  a:\n    steps:\n      - run: x\n\n  \
                b-c: # why\n    name: d\nenv:\n  e:\n";
    assert_eq!(jobs(text), ["a", "b-c"].map(str::to_owned).into());
}
