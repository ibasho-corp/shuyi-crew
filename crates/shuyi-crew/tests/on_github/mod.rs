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
/// The next call to it once there is a file `<bare>-slow` takes that away,
/// and minutes.
pub fn origin(clone: &Path, bare: &Path) {
    let bare = bare.to_string_lossy().replace('\\', "/");
    let script = format!("{bare}-ssh.sh");
    write(
        Path::new(&script),
        &format!(
            "for last; do :; done\nif rm '{bare}-slow' 2>/dev/null; then sleep 150; fi\ncase \"$last\" in\n\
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

/// The stand-in's `gh event` (ticket 0255), at a test's word by files of
/// its folder, `<n>` a pull request's number:
///
/// - `on.<n>` gets a line for each listener that starts, its event types,
///   and `up.<n>` one each time it attaches, which `late.<n>` holds back;
/// - `event.<n>`, taken away, is printed as an event; `again.<n>` has the
///   stream attach anew, as after a reconnect; `kill.<n>` kills it, and
///   `exit.<n>` ends it with that code;
/// - `refuse`, or `refuse.<n>`, ends each listener as it starts: its first
///   line the exit code, the rest what it says;
/// - `subs/` has the account's subscriptions, a file each, no more than
///   `limit` says, and `deleted` a line for each one deleted; `unlisted` has
///   their list fail, a line in `refused-list` each time, and `slow-list`
///   and `slow-delete` have that or a deletion take minutes;
/// - `unresolved` has a number that GitHub has no pull request for: a call
///   that asks for it by number fails whole;
/// - `version` is `gh --version`'s, and `signed-out` has it signed out.
///
/// It ends by itself after about five minutes, should its watcher leave it.
const EVENT: &str = r#"
cd 'FOLDER' || exit 1
case "$1 $2" in
'api graphql')
  case "$*" in *"p$(cat unresolved 2>/dev/null || echo -):pullRequest"*)
    echo "gh: Could not resolve to a PullRequest with the number of $(cat unresolved)." >&2
    exit 1 ;;
  esac
  if [ -e exact ]; then
    ask="asks/$$-$RANDOM"
    printf '%s\n' "$@" end > "$ask"
    if [ -e broken.504 ] && grep -qF -f broken.504 "$ask"; then
      echo 'gh: HTTP 504' >&2
      exit 1
    fi
    cut=0
    if [ -e broken.cut ] && grep -qF -f broken.cut "$ask"; then cut=1; fi
    exec awk -v cut=$cut -f exact.awk exact.txt "$ask"
  fi
  cat github.json; exit 0 ;;
--version*) cat version 2>/dev/null || echo 'gh version 2.108.0 (2026-12-16)'; exit 0 ;;
'auth status')
  [ -e signed-out ] || exit 0
  echo 'You are not logged into any GitHub hosts.' >&2; exit 1 ;;
'event subscription')
  mkdir -p subs
  if [ "$3" = delete ]; then
    if [ -e slow-delete ]; then sleep 150; fi
    echo "$4" >> deleted
    rm "subs/$4" 2>/dev/null || { echo 'HTTP 404: Not Found' >&2; exit 1; }
    exit 0
  fi
  if [ -e slow-list ]; then sleep 150; fi
  if [ -e unlisted ]; then echo x >> refused-list; echo 'HTTP 502: Bad Gateway' >&2; exit 1; fi
  comma=
  printf '['
  for f in subs/*; do
    [ -e "$f" ] || continue
    printf '%s' "$comma"; cat "$f"; comma=,
  done
  echo ']'
  exit 0 ;;
esac
url=$4 types=$6
n=${url##*/}
echo "$types" >> "on.$n"
for f in refuse "refuse.$n"; do
  if [ -e "$f" ]; then
    { read -r code; cat >&2; } < "$f"
    exit "$code"
  fi
done
mkdir -p subs
list=$(printf '%s' "$types" | sed 's/,/","/g')
reused=
for f in subs/*; do
  if grep -qF "\"resourceUrl\":\"$url\"" "$f" 2>/dev/null &&
    grep -qF "\"eventTypes\":[\"$list\"]" "$f"; then reused=$f; fi
done
if [ -z "$reused" ]; then
  if [ -e limit ] && [ "$(ls subs | wc -l)" -ge "$(cat limit)" ]; then
    echo 'could not subscribe: HTTP 422: Subscription limit exceeded' >&2
    exit 1
  fi
  id="sub_own$n"
  printf '{"id":"%s","resourceUrl":"%s","eventTypes":["%s"]}' "$id" "$url" "$list" > "subs/$id"
fi
up() { echo 'Listening for events. Press Ctrl+C to stop.' >&2; echo x >> "up.$n"; }
while [ -e "late.$n" ]; do sleep 0.2; done
up
i=0
while [ $i -lt 1500 ]; do
  i=$((i+1))
  if [ -e "event.$n" ]; then cat "event.$n"; rm "event.$n"; fi
  if rm "again.$n" 2>/dev/null; then up; fi
  if rm "kill.$n" 2>/dev/null; then kill -9 $$; fi
  if [ -e "exit.$n" ]; then code=$(cat "exit.$n"); rm "exit.$n"; exit "$code"; fi
  sleep 0.2
done
exit 8
"#;

/// The stand-in's answer to `api graphql` once [`exact`] was called: of what
/// `exact.txt` has, a key and its JSON a line, only what is asked for.
const EXACT: &str = r#"
NR == FNR { at = index($0, "\t"); row[substr($0, 1, at - 1)] = substr($0, at + 1); next }
/^h[0-9]+=/ { branch[branches++] = substr($0, index($0, "=") + 1) }
/^t[0-9]+=/ { tip[tips++] = substr($0, index($0, "=") + 1) }
/^query=/ { query = $0 }
function add(name, key, none) {
  out = out (out == "" ? "" : ",") "\"" name "\":" (key in row ? row[key] : none)
}
END {
  for (n = 0; n < branches; n++) {
    add("b" n, "b:" branch[n], "{\"totalCount\":0,\"nodes\":[]}")
    add("o" n, "o:" branch[n], "{\"totalCount\":0,\"nodes\":[]}")
  }
  for (n = 0; n < tips; n++) add("c" n, "c:" tip[n], "null")
  while (match(query, /p[0-9]+:pullRequest[(]number:[0-9]+[)][{][.][.][.][lp][}]/)) {
    one = substr(query, RSTART, RLENGTH)
    query = substr(query, RSTART + RLENGTH)
    name = substr(one, 1, index(one, ":") - 1)
    add(name, substr(one, length(one) - 1, 1) ":" substr(name, 2), "null")
  }
  out = "{\"data\":{\"repository\":{" out "}}}"
  print cut ? substr(out, 1, int(length(out) / 2)) : out
}
"#;

/// From now on GitHub, in `dir`, answers only what each query asks for, and
/// keeps it for [`asks`]; [`breaks`] has some fail.
pub fn exact(dir: &Path) {
    write(&dir.join("exact.awk"), EXACT);
    write(&dir.join("exact.txt"), "");
    fs::create_dir_all(dir.join("asks")).unwrap_or_else(|e| panic!("{e}"));
    write(&dir.join("exact"), "");
}

/// How a query fails.
#[derive(Debug, Clone, Copy)]
pub enum Broken {
    /// GitHub gives up on it.
    TimedOut,
    /// Its answer ends in the middle.
    CutShort,
}

/// From now on each query with one of `words` in it fails `how`; with none,
/// no query does.
pub fn breaks(dir: &Path, how: Broken, words: &[&str]) {
    let (this, other) = match how {
        Broken::TimedOut => ("broken.504", "broken.cut"),
        Broken::CutShort => ("broken.cut", "broken.504"),
    };
    if words.is_empty() {
        let _ = fs::remove_file(dir.join(this));
    } else {
        let next = dir.join("broken.next");
        write(&next, &(words.join("\n") + "\n"));
        fs::rename(&next, dir.join(this)).unwrap_or_else(|e| panic!("{e}"));
    }
    let _ = fs::remove_file(dir.join(other));
}

/// One query, as the stand-in had it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The branches, by their names, and the commits it asks for.
    pub branches: Vec<String>,
    pub tips: Vec<String>,
    /// The pull requests it asks for by number.
    pub numbers: Vec<u32>,
    /// Whether it asks for checks, of whatever.
    pub checks: bool,
}

/// Every query since the last call, or since [`exact`].
pub fn asks(dir: &Path) -> Vec<Ask> {
    let mut asks = Vec::new();
    let all = fs::read_dir(dir.join("asks")).unwrap_or_else(|e| panic!("{e}"));
    for file in all {
        let path = file.unwrap_or_else(|e| panic!("{e}")).path();
        let text = fs::read_to_string(&path).unwrap_or_default();
        // One still being written is for the next call.
        if !text.trim_end().ends_with("\nend") || fs::remove_file(&path).is_err() {
            continue;
        }
        let values = |letter: char| -> Vec<String> {
            let of = |line: &str| {
                let (name, value) = line.split_once('=')?;
                let n = name.strip_prefix(letter)?;
                n.parse::<u32>().ok().map(|_| value.trim().to_owned())
            };
            text.lines().filter_map(of).collect()
        };
        let number = |part: &str| {
            let digits = part.split(|c: char| !c.is_ascii_digit()).next();
            digits.and_then(|n| n.parse().ok())
        };
        asks.push(Ask {
            branches: values('h'),
            tips: values('t'),
            numbers: text
                .split("pullRequest(number:")
                .skip(1)
                .filter_map(number)
                .collect(),
            checks: text.contains("checkSuites") || text.contains("statusCheckRollup"),
        });
    }
    asks
}

/// Writes the stand-in `gh` in `dir`: it prints `github.json` there for the
/// reading of the branches' pull requests, `activity.json` for a push's
/// time, `pulls.json` for what ended lately, `view.json` for one by its
/// number, `open.json` for the open ones' list and an empty list for any
/// other; one that isn't there fails it. After [`exact`] it answers only what
/// is asked for.
/// Each call for the branches is a line in `asked`. `gh event` and what
/// else a listener asks is [`EVENT`]'s; with `signed-out` there, nothing on
/// GitHub answers.
pub fn gh(dir: &Path) -> PathBuf {
    let path = dir.join(GH);
    let at = |file: &str| dir.join(file).to_string_lossy().into_owned();
    let script = at("event.sh").replace('\\', "/");
    let folder = dir.to_string_lossy().replace('\\', "/");
    write(&dir.join("event.sh"), &EVENT.replace("FOLDER", &folder));
    let text = if cfg!(windows) {
        format!(
            "@echo off\r\n\
             if \"%~1\"==\"event\" goto event\r\n\
             if \"%~1\"==\"auth\" goto event\r\n\
             if \"%~1\"==\"--version\" goto event\r\n\
             if exist \"{}\" exit /b 4\r\n\
             if exist \"{}\" if \"%~2\"==\"graphql\" goto event\r\n\
             if exist \"{}\" if \"%~2\"==\"graphql\" goto event\r\n\
             if \"%~2\"==\"graphql\" (echo x>>\"{}\"& type \"{}\"& exit /b)\r\n\
             if \"%~2\"==\"repos/o/r/activity\" (type \"{}\"& exit /b)\r\n\
             if \"%~1\"==\"api\" (type \"{}\"& exit /b)\r\n\
             if \"%~2\"==\"view\" (type \"{}\"& exit /b)\r\n\
             if \"%~4\"==\"open\" (type \"{}\"& exit /b)\r\n\
             echo []\r\n\
             exit /b\r\n\
             :event\r\n\
             git -c \"alias.ev=!sh '{script}'\" ev %*\r\n",
            at("signed-out"),
            at("unresolved"),
            at("exact"),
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
             case \"$1\" in event|auth|--version) exec sh '{script}' \"$@\" ;; esac\n\
             [ ! -e '{}' ] || exit 4\n\
             if [ \"$2\" = graphql ] && [ -e '{}' ]; then exec sh '{script}' \"$@\"; fi\n\
             if [ \"$2\" = graphql ] && [ -e '{}' ]; then exec sh '{script}' \"$@\"; fi\n\
             if [ \"$2\" = graphql ]; then echo x >> '{}'; exec cat '{}'; fi\n\
             if [ \"$2\" = repos/o/r/activity ]; then exec cat '{}'; fi\n\
             if [ \"$1\" = api ]; then exec cat '{}'; fi\n\
             if [ \"$2\" = view ]; then exec cat '{}'; fi\n\
             if [ \"$4\" = open ]; then exec cat '{}'; fi\n\
             echo '[]'\n",
            at("signed-out"),
            at("unresolved"),
            at("exact"),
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
/// on. Checks are in the answer for a number alone.
pub fn has(dir: &Path, rows: &[Value]) {
    let numbered = rows;
    let rows: Vec<Value> = rows.iter().map(light).collect();
    let part = list(&rows, |_| true);
    let open = list(&rows, |r| r["state"] == "OPEN");
    let all: serde_json::Map<String, Value> = (0..BRANCHES)
        .flat_map(|n| {
            [
                (format!("b{n}"), part.clone()),
                (format!("o{n}"), open.clone()),
                // By a commit: every one, as Shuyi Crew picks its own.
                (
                    format!("c{n}"),
                    json!({"associatedPullRequests": {"nodes": rows}}),
                ),
            ]
        })
        .collect();
    // Each by its number too (ticket 0256).
    let mut all = all;
    all.extend(
        numbered
            .iter()
            .map(|r| (format!("p{}", r["number"]), r.clone())),
    );
    let answer = json!({"data": {"repository": all}});
    replace(dir, "github.json", &answer.to_string());
    if !dir.join("exact").exists() {
        return;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut line = |key: &str, name: &Value, value: &Value| {
        let name = name
            .as_str()
            .map_or_else(|| name.to_string(), str::to_owned);
        lines.push(format!("{key}:{name}\t{value}\n"));
    };
    for (row, whole) in rows.iter().zip(numbered) {
        let (branch, tip) = (&row["headRefName"], &row["headRefOid"]);
        let own = |r: &Value| r["headRefName"] == *branch;
        line("b", branch, &list(&rows, own));
        line(
            "o",
            branch,
            &list(&rows, |r| own(r) && r["state"] == "OPEN"),
        );
        let nodes = list(&rows, |r| r["headRefOid"] == *tip);
        line("c", tip, &json!({ "associatedPullRequests": nodes }));
        line("l", &row["number"], row);
        line("p", &row["number"], whole);
    }
    replace(dir, "exact.txt", &lines.concat());
}

/// `row` as it is answered where no checks are asked for.
fn light(row: &Value) -> Value {
    let mut row = row.clone();
    if let Some(fields) = row.as_object_mut() {
        fields.remove("commits");
    }
    row
}

/// The list of those of `rows` that are `among` it.
fn list(rows: &[Value], among: impl Fn(&Value) -> bool) -> Value {
    let rows: Vec<&Value> = rows.iter().filter(|r| among(r)).collect();
    json!({"totalCount": rows.len(), "nodes": rows})
}

/// Writes `file` of `dir` anew, never half: a watcher may be reading.
fn replace(dir: &Path, file: &str, text: &str) {
    let next = dir.join(format!("{file}.next"));
    write(&next, text);
    for _ in 0..200 {
        if fs::rename(&next, dir.join(file)).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{file} can't be replaced");
}

/// A pull request `number` of `branch` at `head` into `main`, open, with
/// one green check, which GitHub tested against `base`.
pub fn pr(number: u32, branch: &str, head: &str, base: &str) -> Value {
    json!({"number": number, "title": format!("change {number}"),
        "url": format!("https://github.com/o/r/pull/{number}"),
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
