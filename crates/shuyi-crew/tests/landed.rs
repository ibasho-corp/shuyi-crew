//! A landing reaches the runs that wait on it (ticket 3752), on a clone
//! of a bare `origin` whose items are done once `main`'s `done.txt` names
//! them, with a `gh` that prints files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const GH: &str = if cfg!(windows) { "gh.cmd" } else { "gh.sh" };

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{file}: {e}"));
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

struct Clone {
    dir: PathBuf,
}

impl Clone {
    /// A clone with the items A to F, where C waits for A. `origin`'s
    /// folder has `github.com` in its path, as a GitHub URL has.
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("landed")
            .join(name);
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("clone");
        let origin = root.join("github.com").join("o").join("r.git");
        for d in [&dir.join("fp"), &origin] {
            fs::create_dir_all(d).unwrap_or_else(|e| panic!("{e}"));
        }
        write(
            &dir,
            "shuyi-crew.ron",
            &format!(
                "(version: 1, commands: (items: \"exit 0\", footprint: {:?}, \
                 conflicts: \"x {{ids}}\", graph: Some({:?}), \
                 done: Some(\"git show origin/main:done.txt\"), checks: []), \
                 land: (to: PullRequest))\n",
                print_file("fp/{id}.json"),
                print_file("graph.json"),
            ),
        );
        let items: Vec<Value> = ["A", "B", "C", "D", "E", "F"]
            .iter()
            .map(|id| {
                let waits: &[&str] = if *id == "C" { &["A"] } else { &[] };
                json!({"id": id, "title": format!("Title {id}"), "waits_for": waits})
            })
            .collect();
        write(&dir, "graph.json", &json!({ "items": items }).to_string());
        for id in ["A", "B", "C", "D", "E", "F"] {
            let fp = json!({"paths": [{"path": format!("{id}.rs"), "planned": true,
                                       "reasons": []}], "resources": []});
            write(&dir, &format!("fp/{id}.json"), &fp.to_string());
        }
        write(&dir, "done.txt", "");
        git(&dir, &["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            git(&dir, &["config", key, value]);
        }
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", "start"]);
        let origin = origin.to_string_lossy().replace('\\', "/");
        git(&dir, &["init", "--quiet", "--bare", &origin]);
        git(&dir, &["remote", "add", "origin", &origin]);
        git(&dir, &["push", "--quiet", "origin", "main"]);
        // The host's side, which no commit holds.
        write(&dir, "open.json", "[]");
        write(
            &dir,
            "view.json",
            r#"{"headRefName": "tA-x", "title": "[A] Title A"}"#,
        );
        let at = |file: &str| dir.join(file).to_string_lossy().into_owned();
        let gh = if cfg!(windows) {
            format!(
                "@echo off\r\nif \"%~2\"==\"view\" (type \"{}\") else if \"%~4\"==\"open\" \
                 (type \"{}\") else (echo [])\r\n",
                at("view.json"),
                at("open.json")
            )
        } else {
            format!(
                "#!/bin/sh\nif [ \"$2\" = view ]; then cat '{}'; elif [ \"$4\" = open ]; \
                 then cat '{}'; else echo '[]'; fi\n",
                at("view.json"),
                at("open.json")
            )
        };
        write(&dir, GH, &gh);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.join(GH), fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        Self { dir }
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
        command
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_GH", self.dir.join(GH));
        command
    }

    fn crew(&self, dir: &Path, args: &[&str]) -> Output {
        self.command(dir, args)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
    }

    fn ok(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.crew(dir, args);
        assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    /// `item`'s run in a worktree of its own, on `t<item>-x`, its session
    /// `s-<item>` when `session` says so.
    fn run(&self, item: &str, session: bool) -> PathBuf {
        let path = self.dir.with_file_name(format!("wt-{item}"));
        let branch = format!("t{item}-x");
        let at = path.to_string_lossy().into_owned();
        git(
            &self.dir,
            &["worktree", "add", "--quiet", "-b", &branch, &at],
        );
        let handle = format!("s-{item}");
        let mut args = vec!["journal", "start", item];
        if session {
            args.extend(["--session", &handle]);
        }
        self.ok(&path, &args);
        path
    }

    /// `items` done on `origin`'s main by one commit with `subject`, made
    /// where this clone doesn't see it, then fetched.
    fn land(&self, items: &[&str], subject: &str) -> String {
        let other = self.dir.with_file_name("host");
        if !other.exists() {
            let to = other.to_string_lossy().into_owned();
            let url = git(&self.dir, &["remote", "get-url", "origin"]);
            git(
                &self.dir,
                &["clone", "--quiet", "--branch", "main", &url, &to],
            );
            git(&other, &["config", "user.name", "host"]);
            git(&other, &["config", "user.email", "host@example.invalid"]);
            git(&other, &["config", "commit.gpgsign", "false"]);
        }
        let mut done = fs::read_to_string(other.join("done.txt")).unwrap_or_default();
        for i in items {
            done.push_str(i);
            done.push('\n');
            write(&other, &format!("{i}.rs"), "landed\n");
        }
        write(&other, "done.txt", &done);
        git(&other, &["add", "."]);
        git(
            &other,
            &["commit", "--quiet", "--allow-empty", "-m", subject],
        );
        git(&other, &["push", "--quiet", "origin", "main"]);
        git(&self.dir, &["fetch", "--quiet", "origin"]);
        git(&other, &["rev-parse", "HEAD"])
    }

    fn of_kind(&self, kind: &str) -> Vec<Value> {
        self.ok(&self.dir, &["journal"])
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .filter(|e| e["kind"] == kind)
            .collect()
    }
}

#[test]
fn a_merge_on_the_host_reaches_each_run_that_waits_and_no_other() {
    let c = Clone::new("reaches");
    let a = c.run("A", false);
    let b = c.run("B", false);
    let blocked = c.run("C", false);
    let unrelated = c.run("D", false);
    let body = c.run("E", false);
    let fixes = c.run("F", false);

    // By its pull request, with no reason; and by its id, for a fix.
    c.ok(&b, &["wait-for", "#7", "--why", "it needs A's type"]);
    let fix = ["wait-for", "A", "--why", "main is red", "--reason", "fixes"];
    c.ok(&fixes, &fix);
    let waits = c.of_kind("waits");
    assert_eq!(waits[0]["on"], "A", "{waits:?}");
    assert_eq!(waits[0]["reason"], "builds-on");
    assert_eq!(waits[1]["reason"], "fixes");
    let heard = c.ok(&a, &["inbox", "--peek"]);
    assert_eq!(heard.matches(" waits for A to land").count(), 2, "{heard}");
    write(
        &c.dir,
        "open.json",
        &json!([{"headRefName": "tE-x", "body": "Text.\n\nWaits on: #7 (builds-on)\n"}])
            .to_string(),
    );

    // A merge with no done item writes nothing.
    c.land(&[], "A chore (#6)");
    c.ok(&unrelated, &["inbox"]);
    assert_eq!(c.of_kind("landed"), Vec::<Value>::new());

    let commit = c.land(&["A"], "[A] Title A (#7)");
    c.ok(&unrelated, &["inbox"]);
    c.ok(&unrelated, &["inbox"]);
    let landed = c.of_kind("landed");
    assert_eq!(landed.len(), 1, "{landed:?}");
    let l = &landed[0];
    assert_eq!(
        (&l["item"], &l["pr"], &l["commit"], &l["title"]),
        (&json!("A"), &json!("#7"), &json!(commit), &json!("Title A"))
    );
    assert_eq!(
        l["base"],
        git(&c.dir, &["rev-parse", &format!("{commit}^")])
    );
    let to: Vec<(&str, &str)> = l["to"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|r| {
            (
                r["run"].as_str().unwrap_or_default(),
                r["reason"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        to,
        [
            ("tB-x", "builds-on"),
            ("tC-x", "fixes"),
            ("tE-x", "builds-on"),
            ("tF-x", "fixes")
        ]
    );

    // Each reads what to do, by its reason; the wait itself is over.
    for (dir, ready) in [
        (&b, true),
        (&body, true),
        (&blocked, false),
        (&fixes, false),
    ] {
        let text = c.ok(dir, &["inbox"]);
        assert!(text.contains("landed A Title A (#7, "), "{text}");
        assert!(text.contains("merge `origin/main`"), "{text}");
        assert_eq!(
            text.contains("mark your pull request ready"),
            ready,
            "{text}"
        );
    }
    assert_eq!(c.ok(&unrelated, &["inbox"]), "nothing unread\n");
    let heard = c.ok(&a, &["inbox", "--peek"]);
    assert!(!heard.contains("waits for A"), "{heard}");
    let late = c.crew(&b, &["wait-for", "A", "--why", "x"]);
    assert!(!late.status.success());
    let err = String::from_utf8_lossy(&late.stderr).into_owned();
    assert!(err.contains("on main already"), "{err}");
}

#[test]
fn a_reply_waits_and_a_run_that_shares_what_landed_hears_it_unwoken() {
    let c = Clone::new("reply");
    let a = c.run("A", true);
    let b = c.run("B", true);
    let d = c.run("D", true);
    c.ok(&d, &["say", "A.rs", "--why", "it edits it too"]);
    c.ok(&a, &["say", "x.rs", "--why", "the start"]);
    let said = c.of_kind("intent");
    let id = said[1]["id"].as_str().unwrap_or_default().to_owned();
    c.ok(&b, &["reply", &id, "--kind", "waits", "--why", "its shape"]);
    let waits = c.of_kind("waits");
    assert_eq!(
        (&waits[0]["on"], &waits[0]["to"]),
        (&json!("A"), &json!(id))
    );
    // Nobody speaks for another worktree's run.
    let other = ["wait-for", "A", "--why", "x", "--as", "B"];
    let refused = c.crew(&d, &other);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("wt-B"));

    c.land(&["A"], "[A] Title A (#7)");
    c.ok(&c.dir, &["inbox", "--peek"]);
    let text = c.ok(&d, &["inbox"]);
    assert!(text.contains("shares path:A.rs"), "{text}");
    let wakes: Value =
        serde_json::from_str(&c.ok(&c.dir, &["woke", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    let runs: Vec<&Value> = wakes["wakes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|w| &w["run"])
        .collect();
    assert_eq!(runs, ["tB-x"], "{wakes}");
}

#[test]
fn two_writers_at_once_leave_one_landed_event() {
    let c = Clone::new("race");
    let b = c.run("B", false);
    let d = c.run("D", false);
    c.ok(&b, &["wait-for", "A", "--why", "x"]);
    c.land(&["A"], "[A] Title A (#7)");
    let start = |dir: &Path| {
        c.command(dir, &["inbox", "--peek"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"))
    };
    for mut child in [start(&b), start(&d), start(&c.dir)] {
        let done = child.wait().unwrap_or_else(|e| panic!("{e}"));
        assert!(done.success());
    }
    assert_eq!(c.of_kind("landed").len(), 1);
}

#[test]
fn one_of_many_senders_pushes_and_a_failed_push_is_the_next_ones() {
    let c = Clone::new("wake");
    let b = c.run("B", true);
    let d = c.run("D", false);
    for dir in [&b, &d] {
        c.ok(dir, &["wait-for", "A", "--why", "x"]);
    }
    c.land(&["A"], "[A] Title A (#7)");
    let listed = c.ok(&c.dir, &["woke"]);
    assert!(listed.contains("its session is s-B"), "{listed}");
    assert!(
        listed.contains("D (`tD-x`) waits on it: unreachable"),
        "{listed}"
    );
    let status = c.ok(&c.dir, &["status"]);
    assert!(
        status.contains("waiter       B on tB-x waits on A"),
        "{status}"
    );
    assert!(status.contains("unreachable"), "{status}");
    let line = c.of_kind("landed")[0]["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();

    // N senders at once: one of them is told to push.
    let send = ["woke", line.as_str(), "--to", "B"];
    let senders: Vec<_> = (0..10)
        .map(|_| {
            c.command(&c.dir, &send)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap_or_else(|e| panic!("{e}"))
        })
        .collect();
    let pushes = senders
        .into_iter()
        .map(|s| s.wait_with_output().unwrap_or_else(|e| panic!("{e}")))
        .filter(|out| String::from_utf8_lossy(&out.stdout).contains("[shuyi-landed] A merged"))
        .count();
    assert_eq!(pushes, 1);

    c.ok(&c.dir, &["woke", &line, "--to", "B", "--failed"]);
    assert!(c.ok(&c.dir, &send).contains("to s-B"));
    c.ok(&c.dir, &["woke", &line, "--to", "B", "--sent"]);
    assert_eq!(c.crew(&c.dir, &send).status.code(), Some(3));
    // The unreachable one closes its own wake by reading.
    assert!(c.ok(&d, &["inbox"]).contains("landed A"));
    assert_eq!(c.ok(&c.dir, &["woke"]), "nobody to wake\n");
}
