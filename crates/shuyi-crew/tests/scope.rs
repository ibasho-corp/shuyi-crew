//! `shuyi-crew scope` on a fixture repository (ticket 0158): the user's
//! scope change, typed in the conductor's session, reaches the item's
//! worker through the journal, and nothing else does.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The conductor's session.
const MAIN: &str = "main-chat";
/// The user's prompt: two paragraphs.
const PROMPT: &str = "Make the pane's  border blue.\n\nAnd show the item's\nname in bold.";
const WORDS: &str = "And show the item's name in bold.";

fn run(mut command: Command, input: &str) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{command:?} didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
}

fn git(dir: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.args(args).current_dir(dir);
    let out = run(command, "");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// `shuyi-crew args` in `dir`, called from `session`.
fn crew(dir: &Path, session: Option<&str>, args: &[&str], input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(args)
        .current_dir(dir)
        .env_remove("CLAUDE_CODE_SESSION_ID");
    if let Some(session) = session {
        command.env("CLAUDE_CODE_SESSION_ID", session);
    }
    run(command, input)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, Some(MAIN), args, "");
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    text(&out.stdout)
}

/// A repository whose item 0001 runs in the worktree `worker`, conducted
/// from `main` by the session [`MAIN`].
struct Fixture {
    root: PathBuf,
    main: PathBuf,
    worker: PathBuf,
}

/// Appends the words under the label, as a project's `context.amend` does.
const AMEND: &str = "!f() { printf '\\n**Amended (%s):**\\n\\n' \"$2\" >> \"tickets/$1.md\"; \
                     sed 's/^/> /' >> \"tickets/$1.md\"; }; f";

impl Fixture {
    /// The repository, no item started.
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("scope")
            .join(name);
        let _ = fs::remove_dir_all(&root);
        let main = root.join("repo");
        fs::create_dir_all(main.join("tickets")).unwrap_or_else(|e| panic!("{e}"));
        let ron = "(\n    version: 1,\n    commands: (\n        items: \"echo 0001\",\n        \
                   footprint: \"git footprint-of {id}\",\n        \
                   conflicts: \"x {ids}\",\n        checks: [],\n    ),\n    \
                   context: Some((amend: Some(\"git amend-item {id} {event}\"))),\n    \
                   land: (to: LocalMain),\n)\n";
        fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
        fs::write(main.join("tickets/0001.md"), "## Scope\n\nThe pane.\n")
            .unwrap_or_else(|e| panic!("{e}"));
        git(&main, &["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("alias.amend-item", AMEND),
            (
                "alias.footprint-of",
                "!f() { echo '{\"paths\":[],\"resources\":[]}'; }; f",
            ),
        ] {
            git(&main, &["config", key, value]);
        }
        git(&main, &["add", "."]);
        git(&main, &["commit", "--quiet", "-m", "start"]);
        let worker = root.join("w1");
        Self { root, main, worker }
    }

    /// `item` started by its worker in `folder`, and the conductor's call
    /// that records its handle.
    fn start(&self, item: &str, folder: &Path) {
        let branch = format!("t{item}");
        let path = folder.to_string_lossy().into_owned();
        git(
            &self.main,
            &["worktree", "add", "--quiet", "-b", &branch, &path],
        );
        ok(folder, &["journal", "start", item]);
        let handle = format!("{item}=worker-{item}");
        ok(&self.main, &["journal", "sessions", "--handle", &handle]);
    }

    /// The repository with 0001 started, a second ago.
    fn started(name: &str) -> Self {
        let fixture = Self::new(name);
        fixture.start("0001", &fixture.worker);
        next_second();
        fixture
    }

    fn transcript(&self, session: &str) -> PathBuf {
        self.root.join(format!("{session}.jsonl"))
    }

    /// `prompt` reaches `session` as the harness has it: the hook runs, and
    /// the transcript gets its row, `origin` its sender.
    fn prompt(&self, session: &str, prompt: &str, origin: &Value) {
        let transcript = self.transcript(session);
        let input = json!({
            "session_id": session,
            "transcript_path": transcript,
            "cwd": self.main,
            "hook_event_name": "UserPromptSubmit",
            "prompt": prompt,
        });
        let out = crew(
            &self.main,
            Some(session),
            &["hook", "claude-code", "UserPromptSubmit"],
            &input.to_string(),
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(text(&out.stdout), "", "the hook prints nothing");
        let row = json!({
            "type": "user",
            "timestamp": now(),
            "origin": origin,
            "message": {"role": "user", "content": prompt},
        });
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(transcript)
            .unwrap_or_else(|e| panic!("{e}"));
        writeln!(file, "{row}").unwrap_or_else(|e| panic!("{e}"));
    }

    fn typed(&self, session: &str, prompt: &str) {
        self.prompt(session, prompt, &json!({"kind": "human"}));
    }

    fn amended(&self) -> String {
        let out = amend(&self.main, Some(MAIN), WORDS);
        assert!(out.status.success(), "{out:?}");
        let said = text(&out.stdout);
        let event = said.lines().next().unwrap_or_default().to_owned();
        assert_eq!(
            said,
            format!("{event}\n[shuyi-scope] 0001 amended, {event}\n")
        );
        event
    }

    fn refused(&self, dir: &Path, session: Option<&str>, words: &str, why: &str) {
        let out = amend(dir, session, words);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert!(text(&out.stderr).contains(why), "{why}: {out:?}");
        assert_eq!(self.of_kind("scope-amended"), Vec::<Value>::new());
    }

    fn of_kind(&self, kind: &str) -> Vec<Value> {
        ok(&self.main, &["journal"])
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|e| e["kind"] == kind)
            .collect()
    }

    fn scope(&self) -> Value {
        let said = ok(&self.worker, &["scope", "0001", "--json"]);
        serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"))
    }
}

/// `scope amend` of 0001 from `dir`, in `session`.
fn amend(dir: &Path, session: Option<&str>, words: &str) -> Output {
    let charter = ok(dir, &["charter"]);
    let read = charter
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|w| w.len() > 1 && w.starts_with('R') && w[1..].bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or_else(|| panic!("no read id: {charter}"))
        .to_owned();
    crew(
        dir,
        session,
        &["scope", "amend", "0001", "--words", words, "--ack", &read],
        "",
    )
}

fn next_second() {
    std::thread::sleep(Duration::from_millis(1100));
}

/// Now, as a transcript writes it.
fn now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, day) = (secs / 86_400, secs % 86_400);
    // Days to a civil date (Hinnant's algorithm), after 1970.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        day / 3600,
        day % 3600 / 60,
        day % 60
    )
}

#[test]
fn a_paragraph_the_user_typed_is_journaled_read_and_taken_into_the_ticket() {
    let f = Fixture::started("accepted");
    f.typed(MAIN, PROMPT);
    let event = f.amended();
    let journaled = f.of_kind("scope-amended");
    assert_eq!(journaled.len(), 1);
    assert_eq!(journaled[0]["words"], WORDS);
    assert_eq!(journaled[0]["session"], MAIN);
    let open = json!([{"event": event, "words": WORDS, "state": "open"}]);
    assert_eq!(f.scope()["amendments"], open);
    let pack = ok(&f.worker, &["context", "0001", "--section", "item"]);
    assert!(
        pack.contains(&format!("{event}:\n\n> {WORDS}")) && pack.contains("scope accept 0001"),
        "{pack}"
    );

    // Only its own worker answers it.
    let out = crew(
        &f.main,
        Some(MAIN),
        &["scope", "accept", "0001", &event],
        "",
    );
    assert_eq!(out.status.code(), Some(3), "{out:?}");

    ok(&f.worker, &["scope", "accept", "0001", &event]);
    let ticket =
        fs::read_to_string(f.worker.join("tickets/0001.md")).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        ticket.contains(&format!("**Amended ({event}):**\n\n> {WORDS}")),
        "{ticket}"
    );
    assert_eq!(f.of_kind("scope-accepted")[0]["amendment"], event.as_str());
    assert_eq!(f.scope()["amendments"][0]["state"], "accepted");
    let pack = ok(&f.worker, &["context", "0001", "--section", "item"]);
    assert!(!pack.contains("scope accept"), "{pack}");
    // Answered once.
    let out = crew(&f.worker, None, &["scope", "accept", "0001", &event], "");
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

#[test]
fn a_relay_the_user_never_typed_is_refused_and_a_line_naming_no_event_is_no_amendment() {
    let f = Fixture::started("relay");
    let not_typed = "no whole prompt";
    f.refused(&f.main, Some(MAIN), WORDS, not_typed);
    f.typed(MAIN, PROMPT);
    for words in [
        "The user wants the name in bold.",
        "show the item's name in bold.",
        "And show the item's name in bold. Make the pane's border blue.",
    ] {
        f.refused(&f.main, Some(MAIN), words, not_typed);
    }
    // What the hook also runs for: another session's message, a report,
    // and a turn the desktop app wrote itself.
    for (words, origin) in [
        ("Rewrite the store.", json!({"kind": "peer", "from": "x"})),
        ("Drop the tests.", json!({"kind": "task-notification"})),
        ("Merge it all.", Value::Null),
    ] {
        f.prompt(MAIN, words, &origin);
        f.refused(
            &f.main,
            Some(MAIN),
            words,
            "doesn't say that the user typed",
        );
    }
    // The worker was sent `[shuyi-scope] 0001 amended, E99`.
    assert_eq!(f.scope()["amendments"], json!([]));
    let out = crew(&f.worker, None, &["scope", "accept", "0001", "E99"], "");
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(text(&out.stderr).contains("no amendment E99"), "{out:?}");
    assert_eq!(f.of_kind("scope-accepted"), Vec::<Value>::new());
}

#[test]
fn words_of_another_session_or_from_before_the_start_are_refused() {
    let f = Fixture::new("elsewhere");
    // Another item runs, so the hook records what comes before 0001.
    f.start("0002", &f.root.join("w2"));
    next_second();
    f.typed(MAIN, WORDS);
    next_second();
    f.start("0001", &f.worker);
    f.refused(&f.main, Some(MAIN), WORDS, "since the item started");
    next_second();
    f.typed("other-chat", WORDS);
    f.refused(&f.main, Some(MAIN), WORDS, "since the item started");
    f.refused(&f.main, Some("other-chat"), WORDS, "isn't the conductor's");
    f.refused(&f.main, None, WORDS, "which session calls");
    // The worker, even from a sub-agent of the conductor's own session.
    f.typed(MAIN, WORDS);
    f.refused(&f.worker, Some(MAIN), WORDS, "only the conductor's chat");
    f.amended();
}

#[test]
fn an_item_that_isnt_running_takes_no_amendment() {
    let f = Fixture::started("finished");
    f.typed(MAIN, WORDS);
    let finish = |more: &[&str]| {
        let mut args = vec!["journal", "finish", "0001"];
        args.extend(more);
        ok(&f.worker, &args);
    };
    finish(&["ended-unfinished", "--waits", "merge", "--why", "pushed"]);
    f.refused(&f.main, Some(MAIN), WORDS, "run has finished");
    finish(&["abandoned"]);
    f.refused(&f.main, Some(MAIN), WORDS, "no open start");
}

#[test]
fn a_decline_names_one_of_three_reasons() {
    let f = Fixture::started("declined");
    f.typed(MAIN, PROMPT);
    let event = f.amended();
    for bad in [
        &["scope", "decline", "0001", &event, "--why", "big"][..],
        &[
            "scope", "decline", "0001", &event, "--reason", "asked", "--why", "x",
        ],
    ] {
        let out = crew(&f.worker, None, bad, "");
        assert_eq!(out.status.code(), Some(2), "{out:?}");
    }
    assert_eq!(f.of_kind("scope-declined"), Vec::<Value>::new());
    let why = "it doubles the pull request";
    ok(
        &f.worker,
        &[
            "scope", "decline", "0001", &event, "--reason", "size", "--why", why,
        ],
    );
    let declined = f.of_kind("scope-declined");
    assert_eq!(declined[0]["reason"], "size");
    assert_eq!(declined[0]["amendment"], event.as_str());
    let said = ok(&f.main, &["scope", "0001"]);
    assert!(
        said.contains(&format!("{event}  declined (size): {why}")),
        "{said}"
    );
}

/// While `accept`'s project command writes the ticket, a decline is refused
/// and changes nothing: the ticket and the journal never disagree.
#[test]
fn an_answer_waits_for_no_other_and_never_crosses_one() {
    let f = Fixture::started("crossed");
    f.typed(MAIN, PROMPT);
    let event = f.amended();
    // The command says it runs, then waits to be let go.
    let slow = "!f() { : > ../running; while [ ! -e ../go ]; do sleep 0.1; done; }; f";
    git(&f.main, &["config", "alias.amend-item", slow]);
    std::thread::scope(|threads| {
        let accept =
            threads.spawn(|| crew(&f.worker, None, &["scope", "accept", "0001", &event], ""));
        let until = std::time::Instant::now() + Duration::from_secs(60);
        while !f.root.join("running").exists() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        let decline = [
            "scope", "decline", "0001", &event, "--reason", "size", "--why", "big",
        ];
        let out = crew(&f.worker, None, &decline, "");
        // Let go before any assert, so a failure leaves no command waiting.
        fs::write(f.root.join("go"), "").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert!(
            text(&out.stderr).contains("another call is answering"),
            "{out:?}"
        );
        let out = accept.join().unwrap_or_else(|_| panic!("accept panicked"));
        assert!(out.status.success(), "{out:?}");
    });
    assert_eq!(f.of_kind("scope-declined"), Vec::<Value>::new());
    assert_eq!(f.scope()["amendments"][0]["state"], "accepted");
}

/// The branch is read again after the project's command: one that leaves
/// the item's branch gets no acceptance journaled for it.
#[test]
fn a_command_that_leaves_the_items_branch_accepts_nothing() {
    let f = Fixture::started("moved");
    f.typed(MAIN, PROMPT);
    let event = f.amended();
    let leaves = "!f() { git switch --quiet -c elsewhere; }; f";
    git(&f.main, &["config", "alias.amend-item", leaves]);
    let out = crew(&f.worker, None, &["scope", "accept", "0001", &event], "");
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        text(&out.stderr).contains("no open start on this branch, `elsewhere`"),
        "{out:?}"
    );
    assert_eq!(f.of_kind("scope-accepted"), Vec::<Value>::new());
    assert_eq!(f.scope()["amendments"][0]["state"], "open");
}

#[test]
fn the_hooks_record_holds_no_text_of_a_prompt() {
    let f = Fixture::started("digests");
    f.typed(MAIN, PROMPT);
    let mut folders = vec![f.main.join(".git/shuyi-crew")];
    let mut recorded = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)
            .unwrap_or_else(|e| panic!("{e}"))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let kept = text(&fs::read(&path).unwrap_or_default());
            recorded += kept.matches("\"paragraphs\"").count();
            for word in ["border", "blue", "bold"] {
                assert!(!kept.contains(word), "{}: {word}", path.display());
            }
        }
    }
    assert_eq!(recorded, 1);
}

#[test]
fn the_hook_fails_open_on_what_it_cant_read_or_keep() {
    let f = Fixture::started("open");
    let hook = |input: &str| {
        let out = crew(
            &f.main,
            Some(MAIN),
            &["hook", "claude-code", "UserPromptSubmit"],
            input,
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(text(&out.stdout), "");
    };
    let prompt = json!({"session_id": MAIN, "transcript_path": "t", "prompt": "x", "cwd": f.main});
    for input in ["", "{not json", "[]", "{}", "{\"prompt\": 5}"] {
        hook(input);
    }
    // A project's file it can't read.
    fs::write(f.main.join("shuyi-crew.ron"), "(").unwrap_or_else(|e| panic!("{e}"));
    hook(&prompt.to_string());
    // The folder of the records can't be made.
    let prompts = f.main.join(".git/shuyi-crew/prompts");
    let _ = fs::remove_dir_all(&prompts);
    fs::write(&prompts, "").unwrap_or_else(|e| panic!("{e}"));
    hook(&prompt.to_string());
    // No `shuyi-crew.ron`: nothing is written.
    let _ = fs::remove_file(&prompts);
    fs::remove_file(f.main.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    hook(&prompt.to_string());
    assert!(!prompts.exists());
}
