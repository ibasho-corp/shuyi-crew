//! `shuyi-crew run`, `checks` and the share of the machine they give a
//! command (ticket 0229): fixture repositories in temporary folders, whose
//! commands print the variables and the priority a second process has.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The variable the fixtures' `jobs_env` names.
const VAR: &str = "SHUYI_SHARE_TEST_JOBS";

/// How long a wait may take before it is a hang, on a loaded machine too.
#[cfg(windows)]
const HANG_SECS: u64 = 300;

/// The shell line that prints its shell's niceness: macOS' `nice` prints
/// nothing without a command.
const NICE: &str = "ps -o nice= -p $$ | tr -d \" \"";

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// The share of one of `runs` runs at work.
fn share(runs: usize) -> usize {
    (cores() / runs).max(cores().min(2))
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// `shuyi-crew <args>` in `dir`, with `VAR` set to `var` or not at all.
fn crew(dir: &Path, args: &[&str], var: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command.args(args).current_dir(dir).env_remove(VAR);
    if let Some(var) = var {
        command.env(VAR, var);
    }
    command
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn write(path: &Path, text: &str) {
    fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// A fresh folder for `name`, in no project of its own: outside this
/// repository, whose `shuyi-crew.ron` is found from any folder in it.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("shuyi-crew-share-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// Writes the script that prints, from a second process it starts, `VAR`
/// and the priority; the words that run it.
fn probe(dir: &Path) -> Vec<&'static str> {
    if cfg!(windows) {
        write(
            &dir.join("probe.cmd"),
            &format!(
                "@powershell -NoProfile -Command \"'jobs=' + $env:{VAR}; \
                 'priority=' + (Get-Process -Id $PID).PriorityClass\"\r\n"
            ),
        );
        vec!["cmd", "/D", "/C", ".\\probe.cmd"]
    } else {
        write(
            &dir.join("probe.sh"),
            &format!("sh -c 'echo \"jobs=${VAR}\"; echo \"priority=$({NICE})\"'\n:\n"),
        );
        vec!["sh", "probe.sh"]
    }
}

/// The probe as a line of `shuyi-crew.ron`.
fn probe_line() -> &'static str {
    if cfg!(windows) {
        ".\\probe.cmd"
    } else {
        "sh probe.sh"
    }
}

/// The priority the probe prints for a command below this process's own.
fn lowered() -> String {
    if cfg!(windows) {
        return "BelowNormal".to_owned();
    }
    let out = Command::new("sh")
        .args(["-c", NICE])
        .output()
        .unwrap_or_else(|e| panic!("ps: {e}"));
    let own: i32 = stdout(&out)
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("{e}"));
    (own + 5).min(19).to_string()
}

/// A repository on `main` whose `session` names `VAR`, with `checks`.
fn project(name: &str, checks: &str) -> PathBuf {
    project_landing(name, checks, "")
}

/// [`project`], with `land` in its `land`.
fn project_landing(name: &str, checks: &str, land: &str) -> PathBuf {
    let dir = folder(name).join("repo");
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"x\",\n        \
         footprint: \"y {{id}}\",\n        conflicts: \"z {{ids}}\",\n        \
         checks: [{checks}],\n    ),\n    session: Some((jobs_env: [\"{VAR}\"])),\n    \
         land: ({land}),\n)\n"
    );
    write(&dir.join("shuyi-crew.ron"), &ron);
    probe(&dir);
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    dir
}

/// Starts `n` runs in the journal of `dir`, each in a worktree of its own;
/// the worktrees.
fn runs(dir: &Path, n: usize) -> Vec<PathBuf> {
    (1..=n)
        .map(|i| {
            let tree = dir.with_file_name(format!("run-{i}"));
            let branch = format!("t000{i}-x");
            git(
                dir,
                &[
                    "worktree",
                    "add",
                    "--quiet",
                    "-b",
                    &branch,
                    &tree.to_string_lossy(),
                ],
            );
            let out = crew(&tree, &["journal", "start", &format!("000{i}")], None);
            assert!(out.status.success(), "{out:?}");
            tree
        })
        .collect()
}

/// `run -- <words>` in `dir`.
fn run(dir: &Path, words: &[&str], var: Option<&str>) -> Output {
    let mut args = vec!["run", "--"];
    args.extend(words);
    crew(dir, &args, var)
}

#[test]
fn a_command_gets_its_share_among_the_runs_at_work_and_a_lower_priority() {
    let dir = project("four", "");
    let words = probe(&dir);
    // No run at work: all the cores.
    let out = run(&dir, &words, None);
    assert!(out.status.success(), "{out:?}");
    let said = |jobs: usize| format!("jobs={jobs}\npriority={}\n", lowered());
    assert_eq!(stdout(&out), said(cores()), "{out:?}");

    let trees = runs(&dir, 4);
    let out = run(&trees[0], &words, None);
    assert_eq!(stdout(&out), said(share(4)), "{out:?}");
    // `{jobs}` in the command is the same number.
    let out = if cfg!(windows) {
        run(&trees[0], &["cmd", "/D", "/C", "echo", "j{jobs}"], None)
    } else {
        run(&trees[0], &["echo", "j{jobs}"], None)
    };
    assert_eq!(stdout(&out).trim(), format!("j{}", share(4)), "{out:?}");
    // From the main checkout, which is none of the four, it is a fifth.
    let out = run(&dir, &words, None);
    assert_eq!(stdout(&out), said(share(5)), "{out:?}");
}

#[test]
fn a_variable_the_caller_set_stays() {
    let dir = project("kept", "");
    let out = run(&dir, &probe(&dir), Some("3"));
    assert!(stdout(&out).starts_with("jobs=3\n"), "{out:?}");
}

#[test]
fn a_check_gets_the_same_share_and_priority() {
    let dir = project("checks", &format!("{:?}", probe_line()));
    let trees = runs(&dir, 2);
    let out = crew(&trees[0], &["checks"], None);
    assert!(out.status.success(), "{out:?}");
    let said = format!("jobs={}\npriority={}\n", share(2), lowered());
    assert!(stdout(&out).contains(&said), "{out:?}");
}

/// A landing's checks; that each of its steps that builds gets the same is
/// `run.rs`'s own test.
#[test]
fn a_landings_checks_get_the_same_share_and_priority() {
    let dir = project_landing("land", "", &format!("checks: Some({:?})", probe_line()));
    runs(&dir, 1);
    // A second branch, with no start in the journal: it lands with no
    // report, and its share is the other half. It forked while
    // `shuyi-crew.ron` named another variable: the file of the main it
    // lands on says how it lands, not its own.
    let tree = dir.with_file_name("landing");
    let path = tree.to_string_lossy();
    let file = dir.join("shuyi-crew.ron");
    let ron = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    write(&file, &ron.replace(VAR, "SHUYI_SHARE_TEST_OTHER"));
    git(&dir, &["commit", "--quiet", "--all", "-m", "other"]);
    git(&dir, &["worktree", "add", "--quiet", "-b", "a", &path]);
    write(&file, &ron);
    git(&dir, &["commit", "--quiet", "--all", "-m", "named"]);
    write(&tree.join("note.txt"), "a\n");
    git(&tree, &["add", "."]);
    git(&tree, &["commit", "--quiet", "-m", "a"]);
    let charter = stdout(&crew(&tree, &["charter"], None));
    let ack = charter
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|w| {
            w.strip_prefix('R')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .unwrap_or_else(|| panic!("no read id in {charter}"));
    let out = crew(&tree, &["land", "0009", "--ack", ack], None);
    // A landing shows its steps' output on its standard error.
    let shown = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
    let said = format!("jobs={}\npriority={}\n", share(2), lowered());
    assert!(shown.contains(&said), "{out:?}");
}

#[test]
fn the_exit_code_and_both_streams_are_the_commands_own() {
    let dir = folder("exit");
    let out = if cfg!(windows) {
        run(
            &dir,
            &["cmd", "/D", "/C", "echo out& echo err>&2& exit 7"],
            None,
        )
    } else {
        run(&dir, &["sh", "-c", "echo out; echo err >&2; exit 7"], None)
    };
    assert_eq!(out.status.code(), Some(7), "{out:?}");
    assert_eq!(stdout(&out).trim(), "out");
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "err");
}

/// Windows' own exit codes don't fit in a byte: an access violation's.
#[cfg(windows)]
#[test]
fn an_exit_code_past_a_byte_is_kept() {
    let out = run(
        &folder("wide"),
        &["cmd", "/D", "/C", "exit -1073741819"],
        None,
    );
    assert_eq!(out.status.code(), Some(-1_073_741_819), "{out:?}");
}

/// Stopping `run` alone stops what it started, and what that started: a
/// build never goes on after the call that a caller stopped.
#[cfg(windows)]
#[test]
fn what_run_started_ends_with_it() {
    use std::time::{Duration, Instant};
    let dir = folder("stopped");
    write(
        &dir.join("long.ps1"),
        "$PID | Set-Content pid.tmp\nMove-Item pid.tmp pid\nStart-Sleep 900\n",
    );
    let line = "powershell -NoProfile -ExecutionPolicy Bypass -File long.ps1";
    let mut call = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["run", "--", "cmd", "/D", "/C", line])
        .current_dir(&dir)
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let end = Instant::now() + Duration::from_secs(HANG_SECS);
    while !dir.join("pid").is_file() {
        assert!(Instant::now() < end, "the command never started");
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = fs::read_to_string(dir.join("pid")).unwrap_or_else(|e| panic!("{e}"));
    let pid: u32 = text.trim().parse().unwrap_or_else(|e| panic!("{e}"));
    let runs = || shuyi_crew::process::started(pid).is_some();
    assert!(runs(), "{pid} isn't there to be stopped");
    call.kill().unwrap_or_else(|e| panic!("{e}"));
    let _ = call.wait();
    let end = Instant::now() + Duration::from_secs(HANG_SECS);
    while runs() {
        assert!(Instant::now() < end, "{pid} runs on after its `run`");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A tool that is a script, as npm's are, is found by its bare name.
#[cfg(windows)]
#[test]
fn a_script_is_found_by_its_bare_name() {
    let dir = folder("script");
    write(&dir.join("tool.cmd"), "@echo tool %1\r\n");
    let tool = dir.join("tool");
    let out = run(&dir, &[&tool.to_string_lossy(), "a"], None);
    assert_eq!(stdout(&out).trim(), "tool a", "{out:?}");
}

#[test]
fn outside_a_project_it_still_runs_and_without_a_command_it_is_bad_usage() {
    let dir = folder("bare");
    let out = run(&dir, &probe(&dir), None);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        stdout(&out),
        format!("jobs=\npriority={}\n", lowered()),
        "{out:?}"
    );
    let words = if cfg!(windows) {
        &["cmd", "/D", "/C", "echo", "j{jobs}"][..]
    } else {
        &["echo", "j{jobs}"][..]
    };
    assert_eq!(
        stdout(&run(&dir, words, None)).trim(),
        format!("j{}", cores())
    );
    for args in [&["run"][..], &["run", "--"], &["run", "cargo", "test"]] {
        let out = crew(&dir, args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
    }
    let out = run(&dir, &["no-such-program-of-shuyi"], None);
    assert!(!out.status.success(), "{out:?}");
}

/// Set in a process that burns CPU for the test below: how many it starts,
/// or 0 for one that burns.
const BURN: &str = "SHUYI_SHARE_TEST_BURN";

/// The CPU this process has used so far, in microseconds, by the system's
/// own count.
fn own_cpu() -> u64 {
    #[cfg(windows)]
    {
        let (_, _, kernel, user) = winsafe::HPROCESS::GetCurrentProcess()
            .GetProcessTimes()
            .unwrap_or_else(|e| panic!("{e}"));
        (u64::from(kernel) + u64::from(user)) / 10
    }
    #[cfg(not(windows))]
    {
        use nix::sys::resource::{UsageWho, getrusage};
        use nix::sys::time::TimeValLike as _;
        let used = getrusage(UsageWho::RUSAGE_SELF).unwrap_or_else(|e| panic!("{e}"));
        let micros = used.user_time().num_microseconds() + used.system_time().num_microseconds();
        u64::try_from(micros).unwrap_or_else(|e| panic!("{e}"))
    }
}

/// This test program, running only [`burner`], which burns as `BURN` says.
fn burn(count: u32) -> Vec<String> {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    let mut words = vec![exe.to_string_lossy().into_owned()];
    words.extend(["burner", "--exact", "--ignored", "--nocapture"].map(str::to_owned));
    words.push(format!("--skip={BURN}={count}"));
    words
}

/// The CPU counts in what a burner printed, summed.
fn counted(text: &str) -> u64 {
    text.lines()
        .filter_map(|l| l.split("burned=").nth(1))
        .filter_map(|n| n.trim().parse::<u64>().ok())
        .sum()
}

#[test]
#[ignore = "not a test: the short processes `short_processes_are_counted` starts"]
fn burner() {
    let count: u32 = std::env::args()
        .find_map(|a| a.strip_prefix(&format!("--skip={BURN}="))?.parse().ok())
        .unwrap_or(0);
    let mut children = 0;
    for _ in 0..count {
        let words = burn(0);
        let out = Command::new(&words[0])
            .args(&words[1..])
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        children += counted(&stdout(&out));
    }
    while count == 0 && own_cpu() < 50_000 {
        std::hint::black_box((0..100_000u64).fold(0, |a, b| a ^ std::hint::black_box(b)));
    }
    println!("\nburned={}", children + own_cpu());
}

/// Each is gone long before a look at the running processes would see it.
#[test]
fn short_processes_are_counted() {
    let dir = project("burn", "");
    let tree = runs(&dir, 1).remove(0);
    let words = burn(30);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let out = run(&tree, &words, None);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "", "nothing is odd");
    let own = counted(&stdout(&out));
    assert!(own >= 30 * 50_000, "{out:?}");

    let file = dir.join(".git/shuyi-crew/effort.json");
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let rows: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let row = &rows[0];
    let measured = row["cpu_ms"].as_u64().unwrap_or_else(|| panic!("{text}")) * 1000;
    assert!(
        measured.abs_diff(own) * 4 <= own,
        "measured {measured}, they used {own}"
    );
    let command = row["command"].as_str().unwrap_or_default();
    assert!(command.contains(" burner --exact"), "{text}");
    assert!(!text.contains(&format!("{BURN}=30")), "a value: {text}");

    let out = crew(&tree, &["run", "--report"], None);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("burner --exact"), "{out:?}");
}

#[test]
fn a_row_that_cant_be_read_or_written_changes_nothing() {
    let dir = project("unwritten", "");
    let tree = runs(&dir, 1).remove(0);
    let file = dir.join(".git/shuyi-crew/effort.json");
    let words = if cfg!(windows) {
        ["cmd", "/D", "/C", "echo out& exit 7"].to_vec()
    } else {
        ["sh", "-c", "echo out; exit 7"].to_vec()
    };
    let same = || {
        let out = run(&tree, &words, None);
        assert_eq!(out.status.code(), Some(7), "{out:?}");
        assert_eq!(stdout(&out).trim(), "out");
        assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    };
    // A folder in its place can be neither read nor replaced.
    fs::create_dir_all(file.join("x")).unwrap_or_else(|e| panic!("{e}"));
    same();
    fs::remove_dir_all(&file).unwrap_or_else(|e| panic!("{e}"));
    // A broken file starts anew.
    write(&file, "{");
    same();
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    assert!(text.contains("\"cpu_ms\""), "{text}");
}

/// Stopping `run` stops the command, and `run` ends as the command did.
#[cfg(not(windows))]
#[test]
fn a_signal_reaches_the_command_and_its_end_is_runs_own() {
    use std::os::unix::process::ExitStatusExt as _;
    use std::time::{Duration, Instant};
    let dir = folder("signal");
    let out = run(&dir, &["sh", "-c", "kill -9 $$"], None);
    assert_eq!(out.status.signal(), Some(9), "{out:?}");

    let line = "echo $$ > pid.tmp; mv pid.tmp pid; exec sleep 900";
    let mut call = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["run", "--", "sh", "-c", line])
        .current_dir(&dir)
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let end = Instant::now() + Duration::from_secs(300);
    while !dir.join("pid").is_file() {
        assert!(Instant::now() < end, "the command never started");
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = fs::read_to_string(dir.join("pid")).unwrap_or_else(|e| panic!("{e}"));
    let pid: u32 = text.trim().parse().unwrap_or_else(|e| panic!("{e}"));
    let killed = Command::new("kill")
        .args(["-TERM", &call.id().to_string()])
        .status()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(killed.success(), "{killed:?}");
    let status = call.wait().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(status.signal(), Some(15), "{status:?}");
    assert!(shuyi_crew::process::started(pid).is_none(), "{pid} runs on");
}
