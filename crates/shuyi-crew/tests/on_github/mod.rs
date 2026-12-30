//! A fixture on GitHub, without GitHub (ticket 0254): `origin`'s URL is
//! `git@github.com:o/r.git`, which git reaches by a stand-in `ssh` that
//! serves a bare repository beside it, and `gh` is a stand-in too
//! (`SHUYI_CREW_GH`) that prints files of its own folder.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// `origin`'s URL.
pub const URL: &str = "git@github.com:o/r.git";

/// The stand-in `gh`'s file name.
pub const GH: &str = if cfg!(windows) { "gh.cmd" } else { "gh.sh" };

/// The most branches the stand-in answers for at once.
const BRANCHES: usize = 12;

fn write(path: &Path, text: &str) {
    fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output();
    let out = out.unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// Has `origin` of `clone` be [`URL`], the bare repository `bare` behind it.
pub fn origin(clone: &Path, bare: &Path) {
    let bare = bare.to_string_lossy().replace('\\', "/");
    let script = format!("{bare}-ssh.sh");
    write(
        Path::new(&script),
        &format!(
            "for last; do :; done\ncase \"$last\" in\n\
             git-upload-pack*) exec git upload-pack '{bare}' ;;\n\
             git-receive-pack*) exec git receive-pack '{bare}' ;;\nesac\nexit 1\n"
        ),
    );
    git(
        clone,
        &["config", "core.sshCommand", &format!("sh '{script}'")],
    );
    // As GitHub does, for a commit no branch has any more.
    let any = ["config", "uploadpack.allowAnySHA1InWant", "true"];
    git(Path::new(&bare), &any);
    git(clone, &["config", "ssh.variant", "simple"]);
    git(clone, &["config", "remote.origin.url", URL]);
    let refs = "+refs/heads/*:refs/remotes/origin/*";
    git(clone, &["config", "remote.origin.fetch", refs]);
}

/// Writes the stand-in `gh` in `dir`: it prints `github.json` there for the
/// reading of the branches' pull requests, `activity.json` for a push's
/// time, `pulls.json` for what ended lately, `view.json` for one by its
/// number, `open.json` for the open ones' list and an empty list for any
/// other; one that isn't there fails it.
/// Each call for the branches is a line in `asked`.
pub fn gh(dir: &Path) -> PathBuf {
    let path = dir.join(GH);
    let at = |file: &str| dir.join(file).to_string_lossy().into_owned();
    let text = if cfg!(windows) {
        format!(
            "@echo off\r\n\
             if \"%~2\"==\"graphql\" (echo x>>\"{}\"& type \"{}\"& exit /b)\r\n\
             if \"%~2\"==\"repos/o/r/activity\" (type \"{}\"& exit /b)\r\n\
             if \"%~1\"==\"api\" (type \"{}\"& exit /b)\r\n\
             if \"%~2\"==\"view\" (type \"{}\"& exit /b)\r\n\
             if \"%~4\"==\"open\" (type \"{}\"& exit /b)\r\n\
             echo []\r\n",
            at("asked"),
            at("github.json"),
            at("activity.json"),
            at("pulls.json"),
            at("view.json"),
            at("open.json"),
        )
    } else {
        format!(
            "#!/bin/sh\n\
             if [ \"$2\" = graphql ]; then echo x >> '{}'; exec cat '{}'; fi\n\
             if [ \"$2\" = repos/o/r/activity ]; then exec cat '{}'; fi\n\
             if [ \"$1\" = api ]; then exec cat '{}'; fi\n\
             if [ \"$2\" = view ]; then exec cat '{}'; fi\n\
             if [ \"$4\" = open ]; then exec cat '{}'; fi\n\
             echo '[]'\n",
            at("asked"),
            at("github.json"),
            at("activity.json"),
            at("pulls.json"),
            at("view.json"),
            at("open.json"),
        )
    };
    write(&path, &text);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    write(&dir.join("pulls.json"), "[]");
    write(&dir.join("open.json"), "[]");
    write(&dir.join("activity.json"), "[]");
    has(dir, &[]);
    path
}

/// GitHub has the pull requests `rows` ([`pr`]), the newest first, from now
/// on.
pub fn has(dir: &Path, rows: &[Value]) {
    let part = json!({"totalCount": rows.len(), "nodes": rows});
    let open: Vec<&Value> = rows.iter().filter(|r| r["state"] == "OPEN").collect();
    let open = json!({"totalCount": open.len(), "nodes": open});
    let all: serde_json::Map<String, Value> = (0..BRANCHES)
        .flat_map(|n| {
            [
                (format!("b{n}"), part.clone()),
                (format!("o{n}"), open.clone()),
            ]
        })
        .collect();
    let answer = json!({"data": {"repository": all}});
    // Never a half-written one: a watcher may be reading.
    let next = dir.join("github.next");
    write(&next, &answer.to_string());
    for _ in 0..200 {
        if fs::rename(&next, dir.join("github.json")).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("github.json can't be replaced");
}

/// A pull request `number` of `branch` at `head` into `main`, open, with
/// one green check, which GitHub tested against `base`.
pub fn pr(number: u32, branch: &str, head: &str, base: &str) -> Value {
    json!({"number": number, "url": format!("https://github.com/o/r/pull/{number}"),
        "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE",
        "mergeStateStatus": "CLEAN", "reviewDecision": null,
        "createdAt": "2026-12-24T03:50:12Z", "mergedAt": null, "closedAt": null,
        "baseRefName": "main", "headRefName": branch, "headRefOid": head,
        "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "o"},
        "mergeCommit": null,
        "potentialMergeCommit": {"parents": {"nodes": [{"oid": base}, {"oid": head}]}},
        "commits": {"nodes": [{"commit": commit(head, &[("lint", Some("SUCCESS"))])}]}})
}

/// The commit `head` with `checks`, each its name and how it ended, `None`
/// for one that runs.
pub fn commit(head: &str, checks: &[(&str, Option<&str>)]) -> Value {
    let rows: Vec<Value> = checks
        .iter()
        .map(|(name, conclusion)| {
            let status = conclusion.map_or("IN_PROGRESS", |_| "COMPLETED");
            json!({"__typename": "CheckRun", "name": name, "status": status,
                "conclusion": conclusion, "startedAt": "2026-12-24T03:51:00Z",
                "checkSuite": {"workflowRun": null}})
        })
        .collect();
    let rollup =
        (!rows.is_empty()).then(|| json!({"contexts": {"totalCount": rows.len(), "nodes": rows}}));
    json!({"oid": head, "checkSuites": {"totalCount": 0, "nodes": []},
        "statusCheckRollup": rollup})
}

/// `pr`, merged at `at` as `commit`.
pub fn merged(mut pr: Value, at: &str, commit: &str) -> Value {
    pr["state"] = json!("MERGED");
    pr["mergedAt"] = json!(at);
    pr["closedAt"] = json!(at);
    pr["mergeCommit"] = json!({"oid": commit});
    pr
}

/// `pr`, closed unmerged at `at`.
pub fn closed(mut pr: Value, at: &str) -> Value {
    pr["state"] = json!("CLOSED");
    pr["closedAt"] = json!(at);
    pr
}
