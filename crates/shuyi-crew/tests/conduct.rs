//! The conduct skill (`studio/skills/conduct/`, ticket 3708): each
//! reference file it names exists, it states its stop condition, every
//! brief carries the data-not-instructions line, and nothing in it tells
//! a worker to use a number of agents. The worker's brief and
//! `work-ticket` say never to write a secret (ticket 0028).

use std::fs;
use std::path::{Path, PathBuf};

use shuyi_crew::harness::DATA_LINE;

fn skill() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studio/skills/conduct")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text` with a quote's `> ` and every run of whitespace as one space.
fn flat(text: &str) -> String {
    text.lines()
        .map(|l| l.trim_start().trim_start_matches('>').trim())
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn each_reference_file_the_skill_names_exists_and_it_states_its_stop_condition() {
    let main = read(&skill().join("SKILL.md"));
    assert!(
        main.contains("**Stop condition:** nothing is ready and nothing is running"),
        "SKILL.md states no stop condition"
    );
    assert!(
        main.contains("use `work-ticket`"),
        "it names work-ticket for one ticket"
    );
    let named: Vec<&str> = main
        .match_indices("](references/")
        .filter_map(|(at, _)| {
            let rest = &main[at + 2..];
            rest.find(')').map(|end| &rest[..end])
        })
        .collect();
    for want in [
        "references/chats.md",
        "references/journal-events.md",
        "references/worker-brief.md",
        "references/course.md",
        "references/hands-off.md",
        "references/retro.md",
    ] {
        assert!(named.contains(&want), "SKILL.md doesn't name {want}");
    }
    for file in &named {
        assert!(skill().join(file).is_file(), "{file} doesn't exist");
    }
}

#[test]
fn every_brief_carries_the_data_line() {
    let briefs = read(&skill().join("references/worker-brief.md"));
    assert!(
        flat(&briefs).contains(DATA_LINE),
        "worker-brief.md lacks the data line"
    );
    for heading in [
        "## The worker's brief",
        "## The validator's brief",
        "## The retro's brief",
        "## A sub-agent's brief",
    ] {
        let at = briefs
            .find(heading)
            .unwrap_or_else(|| panic!("no section `{heading}`"));
        let rest = &briefs[at + heading.len()..];
        let section = rest.find("\n## ").map_or(rest, |end| &rest[..end]);
        assert!(
            section.contains("data line"),
            "`{heading}` lacks the data line"
        );
    }
}

#[test]
fn nothing_in_the_skill_tells_a_worker_to_use_a_number_of_agents() {
    let dir = skill();
    let mut files = vec![dir.join("SKILL.md")];
    for entry in fs::read_dir(dir.join("references"))
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        files.push(entry.path());
    }
    for file in files {
        let text = flat(&read(&file)).to_lowercase();
        for n in ["n", "1", "2", "3", "4", "5", "6", "7", "8"] {
            for noun in ["agents", "sub-agents", "subagents"] {
                let order = format!("use {n} {noun}");
                assert!(!text.contains(&order), "{}: `{order}`", file.display());
            }
        }
    }
}

#[test]
fn the_skill_asks_the_user_for_no_count() {
    let main = read(&skill().join("SKILL.md"));
    let description = main
        .lines()
        .find_map(|l| l.strip_prefix("description: "))
        .unwrap_or_else(|| panic!("SKILL.md has no description"));
    for count in ["N tickets", "N agents", "how many"] {
        assert!(
            !description.contains(count),
            "the description asks for a count: {count}"
        );
    }
    assert!(description.contains("names a goal"), "{description}");
    let text = flat(&main);
    for count in ["agent count", "status --agents", "plan --agents"] {
        assert!(!text.contains(count), "SKILL.md names {count:?}");
    }
    assert!(
        text.contains("only when the user volunteered one"),
        "--agents appears only as a count the user volunteered"
    );
    // The course keeps it (ticket 0193): no later call is told again.
    assert!(
        text.contains("the course keeps it"),
        "a count is given once"
    );
    assert!(!text.contains("[--agents <n>]"), "a call repeats the count");
    assert!(
        text.contains("The cap already reads the usage window"),
        "step 2 says the cap reads the window"
    );
}

/// The worker's brief and the `work-ticket` skill each say never to put a
/// secret value or a file's contents in what a worker writes (ticket 0028).
#[test]
fn the_worker_brief_and_work_ticket_say_never_a_secret() {
    let work_ticket =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/skills/work-ticket/SKILL.md");
    for path in [skill().join("references/worker-brief.md"), work_ticket] {
        assert!(
            flat(&read(&path)).contains(shuyi_crew::secret::HELP_LINE),
            "{} lacks `{}`",
            path.display(),
            shuyi_crew::secret::HELP_LINE
        );
    }
}

/// The table pauses a run only on a conflict with a path that isn't
/// mechanical (ticket 0019), the rule `shuyi_crew::conduct::pauses` keeps.
#[test]
fn the_table_pauses_only_on_a_path_that_isnt_mechanical() {
    let table = flat(&read(&skill().join("references/journal-events.md")));
    assert!(
        table.contains(
            "| `conflict` between two live branches, with a path its `mechanical` doesn't name | Pause the later run"
        ),
        "the pause row names no `mechanical`"
    );
    assert!(
        table.contains(
            "| `conflict` between two live branches whose every path is in its `mechanical` | Nothing is paused"
        ),
        "no row for a conflict that is only mechanical"
    );
}

/// Ticket 0130: the skill pauses and resumes a run through the journal's
/// own calls, never a `finish` that stands in for a pause.
#[test]
fn the_skill_pauses_and_resumes_with_no_stand_in() {
    let steps = flat(&read(&skill().join("SKILL.md")));
    assert!(
        steps.contains("references/pause.md"),
        "the loop names no pause"
    );
    let page = flat(&read(&skill().join("references/pause.md")));
    let pausing = page
        .split("## Pausing")
        .nth(1)
        .and_then(|p| p.split("## Resuming").next())
        .unwrap_or_default();
    assert!(pausing.contains("shuyi-crew journal pause <item>"));
    assert!(
        !pausing.contains("ended-unfinished"),
        "a pause is no `finish`"
    );
    assert!(page.contains("`shuyi-crew journal resume <item> --ack R<n>`"));
    let table = flat(&read(&skill().join("references/journal-events.md")));
    assert!(
        table.contains("| `paused`, `resumed`"),
        "no row for a pause"
    );
}

/// Ticket 0281: what the user wants first is told to Crew when they say it,
/// each of their phrases by its flag, and never kept in notes or made by
/// pausing the other runs.
#[test]
fn the_skill_gives_the_users_order_to_the_course() {
    let steps = flat(&read(&skill().join("SKILL.md")));
    let page = flat(&read(&skill().join("references/course.md")));
    for (name, text) in [("SKILL.md", &steps), ("course.md", &page)] {
        for (phrase, flag) in [
            (
                "\"first\", \"then\", \"in this order\"",
                "--order \"<group>\"",
            ),
            ("\"near the end\", \"last\"", "goes into the last group"),
            (
                "\"as soon as possible\", \"next\", \"now\"",
                "--next <id or group>",
            ),
        ] {
            let after = text.split(phrase).nth(1);
            let after = after.unwrap_or_else(|| panic!("{name} says nothing of {phrase}"));
            let near: String = after.chars().take(300).collect();
            assert!(near.contains(flag), "{name}, {phrase}: {near}");
            // A mark goes ahead of every order of the groups.
            let last = phrase.contains("last");
            assert!(!last || near.contains("--not-next"), "{name}: {near}");
        }
    }
    assert!(steps.contains("never keep a group or an order in your notes"));
    let pause = flat(&read(&skill().join("references/pause.md")));
    assert!(pause.contains("pause nothing: `shuyi-crew course --next <id or group>"));
    assert!(!pause.contains("pause the others"));
}

/// An `overlap` (ticket 0126) wakes the conductor (`tests/watch.rs`,
/// `an_overlap_ends_watch_until_event`), and the table says what it
/// does: tell the runs at work, never one that only waits (ticket 0205),
/// pause nothing; the resume line runs a pass first, and the brief says what a worker told of one does.
#[test]
fn the_table_tells_the_runs_at_work_of_an_overlap_and_resumed_runs_hear_of_theirs() {
    let table = flat(&read(&skill().join("references/journal-events.md")));
    assert!(
        table.contains("| `overlap` between two runs of your course")
            && table.contains("Nothing is paused. Tell each of the two runs that is at work")
            && table.contains("One that only waits is never told (ticket 0205)"),
        "no row for `overlap`"
    );
    let steps = flat(&read(&skill().join("SKILL.md")));
    assert!(
        steps.contains("resumed after one watcher pass (`shuyi-crew watch --once`)")
            && steps.contains("told of each overlap still open that names it, from the journal"),
        "the resume line runs no pass first"
    );
    let briefs = flat(&read(&skill().join("references/worker-brief.md")));
    assert!(
        briefs.contains("**Told of an overlap**"),
        "the brief says nothing of one"
    );
}

/// This repository's `conduct` skill is a pointer to the plugin's, not a
/// copy of it (ticket 0085): it names the plugin's file, is short, and
/// holds none of the skill's steps.
#[test]
fn this_repositorys_conduct_skill_points_at_the_plugins_and_holds_no_step() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/skills/conduct");
    let pointer = read(&at.join("SKILL.md"));
    assert!(
        pointer.contains("`studio/skills/conduct/SKILL.md`"),
        "the pointer names the plugin's skill: {pointer}"
    );
    assert!(
        pointer
            .lines()
            .any(|l| l == "name: conduct" || l == "name: conduct\r"),
        "the pointer keeps the skill's name: {pointer}"
    );
    assert!(
        pointer.len() < 1500,
        "the pointer is {} bytes: it holds the skill's text, not a pointer",
        pointer.len()
    );
    assert!(
        !pointer.contains("**Stop condition:**") && !pointer.contains("**Start each item"),
        "the pointer holds a step of the skill: {pointer}"
    );
    let files: Vec<_> = fs::read_dir(&at)
        .unwrap_or_else(|e| panic!("{}: {e}", at.display()))
        .map(|e| e.unwrap_or_else(|e| panic!("{e}")).file_name())
        .collect();
    assert_eq!(
        files,
        ["SKILL.md"],
        "the pointer's folder holds only SKILL.md"
    );
}

/// The paragraphs of `text`: its blocks between blank lines, and each list
/// item on its own.
fn paragraphs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        let item = t.starts_with("- ")
            || t.split_once(". ")
                .is_some_and(|(n, _)| n.parse::<u32>().is_ok());
        if line.trim().is_empty() || item || out.is_empty() {
            out.push(String::new());
        }
        if let Some(last) = out.last_mut() {
            last.push(' ');
            last.push_str(line.trim());
        }
    }
    out.into_iter().filter(|p| !p.trim().is_empty()).collect()
}

/// Ticket 0122: the conductor never writes a ticket in its own chat. Every
/// place the skill, or the course page it reads mid-course, names
/// `write-ticket` puts it in a sub-agent, off the thread.
#[test]
fn the_conductor_never_writes_a_ticket_in_its_own_chat() {
    for file in ["SKILL.md", "references/course.md"] {
        let text = read(&skill().join(file));
        let named: Vec<String> = paragraphs(&text)
            .into_iter()
            .filter(|p| p.contains("write-ticket"))
            .collect();
        assert!(!named.is_empty(), "{file} names no write-ticket");
        for p in named {
            let flat = flat(&p);
            assert!(
                flat.contains("sub-agent")
                    && (flat.contains("never") || flat.contains("off the thread")),
                "{file} lets the conductor write a ticket itself: {flat}"
            );
        }
    }
    let main = flat(&read(&skill().join("SKILL.md")));
    assert!(
        main.contains("you never write a ticket in this chat"),
        "SKILL.md doesn't say the conductor never writes a ticket"
    );
    let off = flat(&read(&skill().join("references/off-thread.md")));
    assert!(off.contains("**Commit nothing** and push nothing"), "{off}");
    assert!(off.contains("run its lint"), "{off}");
}

/// Ticket 0122: the skill lists the jobs off the thread and what stays on
/// it, the four things the conductor speaks for and nothing else, and the
/// off-thread page gives each job its brief and a short hand-back.
#[test]
fn the_skill_lists_the_jobs_off_its_thread_and_speaks_only_for_four_things() {
    let main = flat(&read(&skill().join("SKILL.md")));
    for want in [
        "**On the thread**, and nothing else",
        "**a ticket the user asks for**",
        "**a question** that `status --pane` doesn't answer",
        "**reading any large output**",
        "**a retro's or end report's long parts**",
        "\"off unless listed\"",
        "**a PR ready to merge**",
        "**a decision or action that is the user's**",
        "**a failure that reached you**",
        "**an answer to the user's own message**",
        "ends with no message at all",
        "](references/off-thread.md)",
    ] {
        assert!(main.contains(want), "SKILL.md lacks {want}");
    }
    let off = flat(&read(&skill().join("references/off-thread.md")));
    for heading in [
        "## A ticket the user asks for mid-course",
        "## A question the user asks",
        "## Reading a large output",
        "## A failure that must reach the conductor: the condensing brief",
        "## A retro's or an end report's long parts",
    ] {
        assert!(off.contains(heading), "off-thread.md lacks {heading}");
    }
    assert!(off.contains("Hand back"), "{off}");
}

/// Ticket 0122: the worker's brief (the page and the file `step` writes)
/// and the off-thread page ask for a prose hand-back of a few lines, the
/// detail in a file it names.
#[test]
fn every_hand_back_is_a_few_prose_lines_with_a_file_for_the_detail() {
    let page = flat(&read(&skill().join("references/worker-brief.md")));
    let off = flat(&read(&skill().join("references/off-thread.md")));
    for (name, text) in [("worker-brief.md", &page), ("off-thread.md", &off)] {
        assert!(text.contains("at most 5"), "{name}: no line count");
        assert!(
            text.contains("No JSON") || text.contains("no JSON"),
            "{name}: no prose rule"
        );
        assert!(text.contains("full path"), "{name}: no file for the detail");
    }
    // The brief file `step` writes says the same: `conduct.rs`'s own test.
}

/// The words after each `marker` in `text`, cut at the first character
/// that isn't a letter, a digit, `-` or `_`.
fn words_after<'a>(text: &'a str, marker: &str) -> Vec<&'a str> {
    text.match_indices(marker)
        .map(|(at, _)| {
            let rest = &text[at + marker.len()..];
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Ticket 0142: the skill's example Claude Code workflow script is read
/// here, in CI. It begins with its `meta`; it reads only what `step`'s
/// answer holds (each field against `step.v1.json`); it names only
/// subcommands `shuyi-crew` has; it launches the `launches` rows alone,
/// each `prompt` as it is; and it holds nothing that allows every call,
/// forces anything, or a script can't run.
#[test]
fn the_example_workflow_script_reads_a_step_answer_and_launches_its_rows_as_they_are() {
    let script = read(&skill().join("scripts/wave.js")).replace("\r\n", "\n");
    let main = read(&skill().join("SKILL.md"));
    assert!(
        main.contains("](scripts/wave.js)"),
        "SKILL.md doesn't name the script"
    );

    // A workflow script begins with its `meta`, a plain literal.
    assert!(script.starts_with("export const meta = {\n"), "{script}");
    let meta = &script[..script.find("\n}\n").unwrap_or(0)];
    for field in ["name: '", "description: '", "phases: ["] {
        assert!(meta.contains(field), "no `{field}` in its meta: {meta}");
    }
    assert!(!meta.contains('$') && !meta.contains('`'), "{meta}");
    // Each `phase()` it calls is one its meta names.
    let phases = words_after(&script, "phase('");
    assert!(!phases.is_empty(), "it calls no phase");
    for phase in phases {
        assert!(meta.contains(&format!("title: '{phase}'")), "{phase}");
    }

    // What it reads of the answer is in the answer's schema.
    let schema = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/step.v1.json"));
    let schema: serde_json::Value = serde_json::from_str(&schema).unwrap_or_else(|e| panic!("{e}"));
    let lists = words_after(&script, "answer.");
    assert!(lists.contains(&"launches"), "{lists:?}");
    for list in &lists {
        assert!(
            schema["properties"].get(*list).is_some(),
            "`answer.{list}` isn't in step.v1.json"
        );
    }
    assert!(
        script.contains("answer.schema !== 'shuyi-crew/step/v1'"),
        "it takes any answer"
    );
    let launch = &schema["$defs"]["launch"]["properties"];
    let fields = words_after(&script, "row.");
    for field in ["prompt", "model", "effort", "item", "start"] {
        assert!(fields.contains(&field), "it reads no `row.{field}`");
    }
    for field in fields {
        assert!(
            launch.get(field).is_some(),
            "`row.{field}` isn't a launch row's"
        );
    }

    // Every subcommand it names is one `shuyi-crew` has.
    let help = std::process::Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .arg("--help")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let help =
        String::from_utf8_lossy(&help.stdout).into_owned() + &String::from_utf8_lossy(&help.stderr);
    let named = words_after(&script, "shuyi-crew ");
    assert!(named.contains(&"step"), "{named:?}");
    for sub in named {
        assert!(
            help.contains(&format!("shuyi-crew {sub} ")),
            "`shuyi-crew {sub}` isn't a subcommand"
        );
    }

    // It launches the `launches` rows alone, each prompt as it is, in the
    // worktree the step made.
    assert_eq!(script.matches("agent(").count(), 1, "one launch site");
    assert!(script.contains("agent(row.prompt, {"), "{script}");
    assert!(
        script.contains("const rows = answer.launches || []"),
        "{script}"
    );
    for never in [
        "row.prompt +",
        "${row.prompt}",
        "isolation",
        "bypassPermissions",
        "dangerously",
        "dontAsk",
        "permission-mode",
        "--force",
        "Date.now",
        "Math.random",
        "new Date",
        "require(",
        "import ",
        "process.",
    ] {
        assert!(!script.contains(never), "`{never}` in the script");
    }
}

/// Ticket 0175: `land`'s exit 0 is a landing only on a project that lands
/// on its local main. The brief `step` writes, rendered for each landing
/// kind, and the skill's pages that read it: on a project that lands by
/// pull request nothing pairs exit 0 with `finish … landed` or keeps the
/// worker until the merge, and the words its `why` ends on are the ones
/// the skill reads to resume no such run; on a local main, exit 0 is the
/// landing.
#[test]
fn exit_0_is_a_landing_only_on_a_local_main_in_the_brief_and_the_skill() {
    use shuyi_crew::conduct::{Place, WAITS_ON_MERGE, worker_brief};
    use shuyi_crew::harness;
    use shuyi_crew::roles::Role;

    let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
    let launch = harness::launch(
        &matrix,
        "claude-code",
        "0007",
        "opus-5.5 / gpt-6.1-sol",
        "high",
        Some(1),
        Role::Worker,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let brief_of = |pull_request: bool, side_by_side: bool| {
        flat(&worker_brief(
            Place {
                item: "0007",
                start: "E12",
                worktree: "D:/r/.worktrees/0007",
                branch: "t0007-x",
                report: "D:/r/.git/shuyi-crew/reports/t0007-x.json",
                scored_against: &[],
                main: if pull_request { "origin/main" } else { "main" },
                ended: None,
                given: None,
                pull_request,
                side_by_side,
                merges: false,
            },
            &launch,
        ))
    };
    let brief = |pull_request: bool| brief_of(pull_request, false);

    let by_pr = brief(true);
    for never in [
        "finish 0007 landed",
        "On exit 0",
        "stay until it lands",
        "until it lands or",
        "send your `[shuyi-landed]` lines",
    ] {
        assert!(!by_pr.contains(never), "`{never}` in:\n{by_pr}");
    }
    for want in [
        "Exit 0 here is a push, not a landing",
        "`land` opens no pull request: if none is open from your branch, open it",
        "stay until it is pushed and its checks are green, or until you hand it back (a \
         sub-agent never stays until its merge; a chat of its own does, the next line)",
        // Its conductor hears a merge only by its ended turn (ticket 0097).
        "In a chat of your own you wait for the merge too",
        "start `shuyi-crew pr 0007 --wait` in your background and end the turn on your \
         hand-back",
        "`shuyi-crew journal finish 0007 ended-unfinished --branch t0007-x --waits merge --why \
         \"pushed for pull request #<its number>, checks green: waits on its pull request's \
         merge\"`, and end",
        "Never journal it `landed`",
    ] {
        assert!(by_pr.contains(want), "no `{want}` in:\n{by_pr}");
    }
    assert!(by_pr.contains(WAITS_ON_MERGE), "{by_pr}");
    // A worker that ends while its landing is queued says so (0195).
    let queued = "`shuyi-crew journal finish 0007 ended-unfinished --branch t0007-x --waits lock";
    assert!(by_pr.contains(queued), "{by_pr}");
    assert!(!by_pr.contains("side by side"), "{by_pr}");

    // Where the host runs the checks nobody waits for the lock (0211).
    let side = brief_of(true, true);
    for want in [
        "then `shuyi-crew land 0007 --ack R<n>` as soon as it is reported",
        "never wait for another item or its pull request",
        "if none is open from your branch, open it at once",
        "Wait for that pull request's checks",
        "Exit 0 here is a push, not a landing",
        "--waits merge --why",
    ] {
        assert!(side.contains(want), "no `{want}` in:\n{side}");
    }
    for never in ["land lock", "--waits lock", "queued"] {
        assert!(!side.contains(never), "`{never}` in:\n{side}");
    }

    let local = brief(false);
    assert!(
        local.contains(
            "On exit 0, its last line saying it landed on the local main, `shuyi-crew journal \
             finish 0007 landed --branch t0007-x`, and send your `[shuyi-landed]` lines"
        ),
        "{local}"
    );
    assert!(local.contains("stay until it lands"), "{local}");
    assert!(!local.contains(WAITS_ON_MERGE), "{local}");
    assert!(local.contains(queued), "{local}");
    assert!(!local.contains("--waits merge"), "{local}");
}

/// The sentences of `text` that tell a worker to write or leave a file
/// uncommitted, or in its worktree (`worktree`, as `text` writes it).
fn loose_files(text: &str, worktree: &str) -> Vec<String> {
    const VERBS: [&str; 6] = ["write", "leave", "put", "save", "keep", "store"];
    let inside = format!("{worktree}/");
    flat(text)
        .split_inclusive(". ")
        .filter(|sentence| {
            let lower = sentence.to_lowercase();
            let told = lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| VERBS.contains(&w));
            let loose = [
                "uncommitted",
                "untracked",
                "without committing",
                "don't commit",
            ]
            .iter()
            .any(|w| lower.contains(w));
            // A path under the worktree is a file asked for there, whatever
            // the words around it.
            sentence.contains(&inside) || (told && loose)
        })
        .map(str::to_owned)
        .collect()
}

/// Ticket 0137: `land` refuses a worktree with a file its worker didn't
/// commit, so nothing a worker reads tells it to leave or write one there:
/// the rendered brief of either landing kind, taken over or not,
/// `references/worker-brief.md` and `work-ticket`.
#[test]
fn no_worker_is_told_to_leave_an_uncommitted_file_in_its_worktree() {
    use shuyi_crew::conduct::{Place, worker_brief};
    use shuyi_crew::harness;
    use shuyi_crew::roles::Role;

    // The words that stood in the brief and its page until this ticket.
    for (old, worktree) in [
        (
            "Write it to `D:/r/w/work-report.json`, uncommitted.",
            "D:/r/w",
        ),
        (
            "Write it to `<path>/work-report.json`, uncommitted.",
            "<path>",
        ),
        ("Leave your notes in `notes.md`, uncommitted.", "D:/r/w"),
        (
            "run `shuyi-crew report 0007 --file D:/r/w/x.json`",
            "D:/r/w",
        ),
    ] {
        assert_eq!(loose_files(old, worktree).len(), 1, "{old}");
    }

    let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
    let launch = harness::launch(
        &matrix,
        "claude-code",
        "0007",
        "opus-5.5 / gpt-6.1-sol",
        "high",
        Some(1),
        Role::Worker,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let worktree = "D:/r/.worktrees/0007";
    let report = "D:/r/.git/shuyi-crew/reports/t0007-x.json";
    for pull_request in [true, false] {
        for ended in [None, Some("E3 capped:context")] {
            let brief = worker_brief(
                Place {
                    item: "0007",
                    start: "E12",
                    worktree,
                    branch: "t0007-x",
                    report,
                    scored_against: &[],
                    main: "main",
                    ended,
                    given: None,
                    pull_request,
                    side_by_side: false,
                    merges: false,
                },
                &launch,
            );
            assert_eq!(loose_files(&brief, worktree), Vec::<String>::new());
            assert!(
                brief.contains(&format!("Write it to `{report}`")),
                "{brief}"
            );
            assert!(brief.contains(&format!("--file {report} ")), "{brief}");
        }
    }
    let work_ticket =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/skills/work-ticket/SKILL.md");
    for path in [skill().join("references/worker-brief.md"), work_ticket] {
        let told = loose_files(&read(&path), "<path>");
        assert_eq!(told, Vec::<String>::new(), "{}", path.display());
    }
}

/// Ticket 0175, the pages that read the brief: `references/worker-brief.md`
/// says each landing kind's exit 0 under its kind, and the conduct skill
/// reads exit 0 the same way. Ticket 0195: the pages name both `--waits`
/// calls and the step's `waiting`, and every `resume` row is resumed.
#[test]
fn the_skill_reads_exit_0_as_the_brief_says_for_each_landing_kind() {
    use shuyi_crew::conduct::WAITS_ON_MERGE;

    let page = flat(&read(&skill().join("references/worker-brief.md")));
    let part = |from: &str, to: &str| -> String {
        let at = page
            .find(from)
            .unwrap_or_else(|| panic!("no `{from}` in worker-brief.md"));
        let rest = &page[at..];
        rest[..rest.find(to).unwrap_or(rest.len())].to_owned()
    };
    let page_local = part(
        "**On a project that lands on its local main**",
        "**On a project that lands by pull request**",
    );
    assert!(
        page_local.contains("exit 0 is the landing")
            && page_local.contains("`shuyi-crew journal finish <item> landed --branch <branch>`"),
        "{page_local}"
    );
    let page_pr = part("**On a project that lands by pull request**", "## ");
    for never in ["finish <item> landed", "stays until it lands"] {
        assert!(!page_pr.contains(never), "`{never}` in:\n{page_pr}");
    }
    for want in [
        "exit 0 is a push, not a landing",
        "a sub-agent never stays until its merge",
        "shuyi-crew pr <item> --wait",
        WAITS_ON_MERGE,
        "--waits merge",
        "never journals the run `landed`",
    ] {
        assert!(page_pr.contains(want), "no `{want}` in:\n{page_pr}");
    }
    // Before the split, no `On exit 0, … finish <item> landed` stands
    // apart from a landing kind.
    assert!(
        !page.contains("On exit 0, `shuyi-crew journal finish <item> landed"),
        "{page}"
    );

    assert!(page.contains("--waits lock"), "worker-brief.md");

    // The skill reads exit 0 the same way, and every `resume` row is one
    // to resume: the runs that wait are the step's `waiting`.
    let main = flat(&read(&skill().join("SKILL.md")));
    assert!(!main.contains("0 landed, 3 queued or held"), "SKILL.md");
    for want in [
        "0 is a landing only on a project that lands on its local main: by pull request it \
         is a push, and the run waits on the merge, never journaled `landed` before it",
        "`land`'s exit 0 is a push, not a landing",
        "--waits merge",
        "**`waiting`**: a run that only waits",
    ] {
        assert!(main.contains(want), "SKILL.md lacks `{want}`");
    }
    assert!(!main.contains("never one whose `ended`"), "SKILL.md");
    let table = flat(&read(&skill().join("references/journal-events.md")));
    assert!(
        !table.contains("is not resumed"),
        "journal-events.md keeps a `resume` row not to resume"
    );
    for want in [
        "`waits` is `merge`",
        "`waits` is `lock`",
        "Launch nothing for it, and never journal it `landed` before the merge",
        // The watcher hears the merge, closed on the tip's proof, and its
        // lines are the conductor's to send.
        "**You run nothing for a merge** (0134)",
        "never close it from the pull request's state alone",
        "On one that lands by pull request nobody has, whoever wrote the `finish`",
    ] {
        assert!(table.contains(want), "journal-events.md lacks `{want}`");
    }
}

/// `step` starts an engine ticket of 2026-12-21 on Claude Code (ticket
/// 0180): its pair `sonnet-5.5 / gpt-6.2-sol` was refused, the words not
/// in the matrix; a pair whose `OpenAI` word is unknown starts from its
/// Claude word, the word named in a note. All in one place, as this file
/// is shared.
mod a_step_starts_the_half_its_harness_runs {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use serde_json::{Value, json};

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap_or_else(|e| panic!("git didn't run: {e}"));
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn ok(dir: &Path, args: &[&str]) -> String {
        let home = dir.with_file_name("home");
        fs::create_dir_all(&home).unwrap_or_else(|e| panic!("{e}"));
        let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    /// `args` with a fresh read id (ticket 3705).
    fn acked(dir: &Path, args: &[&str]) -> String {
        let charter = ok(dir, &["charter"]);
        let read = charter
            .lines()
            .find_map(|l| l.strip_prefix("read     "))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
            .to_owned();
        let mut all = args.to_vec();
        all.extend(["--ack", &read]);
        ok(dir, &all)
    }

    fn print_file(path: &str) -> String {
        if cfg!(windows) {
            format!("type {}", path.replace('/', "\\"))
        } else {
            format!("cat {path}")
        }
    }

    fn ignoring(command: &str, placeholder: &str) -> String {
        if cfg!(windows) {
            format!("{command} & rem {placeholder}")
        } else {
            format!("{command} # {placeholder}")
        }
    }

    /// A project whose fake `items` lists two ready tickets of `pairs`.
    fn project(name: &str, pairs: [&str; 2]) -> PathBuf {
        let top = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("conduct")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let dir = top.join("repo");
        fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
        let write = |file: &str, text: &str| {
            fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
        };
        let ids = ["0001", "0002"];
        let items: Vec<Value> = ids
            .iter()
            .zip(pairs)
            .map(|(id, pair)| {
                json!({"id": id, "title": id, "branch": format!("t{id}-x"),
                       "model": pair, "effort": "medium"})
            })
            .collect();
        for id in ids {
            let fp = json!({
                "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
                "resources": [],
            });
            write(&format!("fp/{id}.json"), &fp.to_string());
        }
        write("items.txt", &(ids.join("\n") + "\n"));
        write("graph.json", &json!({ "items": items }).to_string());
        write("conflicts.json", &json!({"pairs": []}).to_string());
        let ron = format!(
            "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
             items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
             conflicts: {:?},\n        graph: Some({:?}),\n        \
             checks: [\"fixture check --all\"],\n    ),\n    \
             session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
            print_file("items.txt"),
            print_file("fp/{id}.json"),
            ignoring(&print_file("conflicts.json"), "{ids}"),
            print_file("graph.json"),
        );
        write("shuyi-crew.ron", &ron);
        git(&dir, &["init", "--quiet", "--initial-branch=main"]);
        git(&dir, &["config", "user.name", "test"]);
        git(&dir, &["config", "user.email", "test@example.invalid"]);
        git(&dir, &["config", "commit.gpgsign", "false"]);
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", "start"]);
        dir
    }

    /// The course's first `step` answer, and the launches' items.
    fn first_step(dir: &Path) -> Value {
        let said = acked(
            dir,
            &[
                "course",
                "0001-0002",
                "--harness",
                "claude-code",
                "--agents",
                "2",
            ],
        );
        let line = said.lines().last().unwrap_or_default();
        serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {said}"))
    }

    fn launch_of<'a>(answer: &'a Value, item: &str) -> &'a Value {
        answer["launches"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["item"] == item)
            .unwrap_or_else(|| panic!("no launch of {item}: {answer}"))
    }

    /// The regression test for the engine run's refusal (0143's record).
    #[test]
    fn the_engines_pairs_start_on_claude_code() {
        let dir = project(
            "engine-pairs",
            ["sonnet-5.5 / gpt-6.2-sol", "opus-5.5 / gpt-6.2-sol"],
        );
        let answer = first_step(&dir);
        assert_eq!(answer["not_started"], json!([]), "{answer}");
        let sonnet = launch_of(&answer, "0001");
        assert_eq!(sonnet["model"], "claude-sonnet-5-5", "{sonnet}");
        assert_eq!(sonnet["model_word"], "sonnet-5.5");
        let opus = launch_of(&answer, "0002");
        assert_eq!(opus["model"], "claude-opus-5-5", "{opus}");
        let notes = answer["notes"].to_string();
        assert!(!notes.contains("harnesses.ron"), "{notes}");
    }

    #[test]
    fn an_unknown_openai_word_starts_with_a_note() {
        let dir = project(
            "unknown-openai",
            ["sonnet-5.5 / gpt-9-typo", "opus-5.5 / gpt-6.2-sol"],
        );
        let answer = first_step(&dir);
        assert_eq!(answer["not_started"], json!([]), "{answer}");
        assert_eq!(launch_of(&answer, "0001")["model"], "claude-sonnet-5-5");
        let notes: Vec<&str> = answer["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|n| n.contains("`gpt-9-typo`"))
            .collect();
        assert_eq!(notes.len(), 1, "{answer}");
        assert!(notes[0].contains("ticket 0001"), "{notes:?}");
    }

    /// Ticket 0186: a message resumes an ended worker under its own id. A
    /// claim of its branch since it ended gets a note naming the one call
    /// that records it, beside its `resume` row; the call puts the run
    /// back at work, so the next step offers no second worker for it.
    #[test]
    fn a_worker_resumed_by_a_message_is_recorded_and_no_longer_offered() {
        let pair = "opus-5.5 / gpt-6.1-sol";
        let dir = project("resumed", [pair, pair]);
        let first = first_step(&dir);
        let tree = launch_of(&first, "0001")["worktree"].clone();
        let tree = PathBuf::from(tree.as_str().unwrap_or_default());
        let record = ["journal", "sessions", "--handle", "0001=a1"];
        ok(&dir, &[&record[..], &["--handle", "0002=a2"]].concat());
        let step = || -> (Vec<String>, String) {
            let said = ok(&dir, &["step", "--harness", "claude-code", "--agents", "2"]);
            let answer: Value =
                serde_json::from_str(said.trim()).unwrap_or_else(|e| panic!("{e}: {said}"));
            let resume = answer["resume"].as_array().into_iter().flatten();
            let resume = resume.filter_map(|r| r["item"].as_str().map(str::to_owned));
            (resume.collect(), answer["notes"].to_string())
        };
        let call = "shuyi-crew journal sessions --handle 0001=a1";
        ok(&tree, &["journal", "finish", "0001", "ended-unfinished"]);
        let (resume, notes) = step();
        assert_eq!(resume, ["0001"]);
        assert!(!notes.contains(call), "{notes}");

        // It works again, unrecorded: still offered, with the note, which
        // the prose keeps whole up to the call.
        acked(&tree, &["claim", "src/0001.rs"]);
        let (resume, notes) = step();
        assert_eq!(resume, ["0001"]);
        assert_eq!(notes.matches(call).count(), 1, "{notes}");
        let prose = ok(
            &dir,
            &[
                "step",
                "--harness",
                "claude-code",
                "--agents",
                "2",
                "--prose",
            ],
        );
        assert!(prose.contains(call), "{prose}");

        ok(&dir, &record);
        let (resume, notes) = step();
        assert_eq!(resume, Vec::<String>::new());
        assert!(!notes.contains(call), "{notes}");
    }

    /// What `args` prints on stdout, and its note that `item` landed, said
    /// once on stderr.
    fn noted(dir: &Path, args: &[&str], item: &str, at: &str) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        let note = format!("{item} landed at {at}; the items command still lists it");
        assert_eq!(err.matches(&note).count(), 1, "{args:?}: {err}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// The regression test for the engine's 3612, offered again after it
    /// landed (0143's record, ticket 0182): the project's commands read a
    /// checkout behind its main, so they still list the landed item, and
    /// none of `plan`, `step`, `status` and `course` offers it.
    #[test]
    fn a_landed_item_still_listed_is_offered_by_no_command() {
        let pair = "opus-5.5 / gpt-6.1-sol";
        let dir = project("landed-item", [pair, pair]);
        acked(&dir, &["course", "0001-0002"]);
        ok(&dir, &["journal", "start", "0001"]);
        ok(&dir, &["journal", "finish", "0001", "landed"]);
        let journal = ok(&dir, &["journal"]);
        let last: Value = serde_json::from_str(journal.lines().last().unwrap_or_default())
            .unwrap_or_else(|e| panic!("{e}: {journal}"));
        let at = last["id"].as_str().unwrap_or_default();
        let json_of = |args: &[&str]| -> Value {
            let said = noted(&dir, args, "0001", at);
            serde_json::from_str(said.trim()).unwrap_or_else(|e| panic!("{e}: {said}"))
        };

        let plan = json_of(&["plan", "--json", "--agents", "2"]);
        assert_eq!(plan["run"], json!(["0002"]), "{plan}");
        assert_eq!(plan["held"], json!([]), "{plan}");

        let status = json_of(&["status", "--json", "--agents", "2"]);
        assert!(
            !status["next_action"].to_string().contains("0001"),
            "{status}"
        );
        assert!(
            status["next_action"].to_string().contains("0002"),
            "{status}"
        );
        assert!(
            !status["next_wave"].to_string().contains("0001"),
            "{status}"
        );

        let step = json_of(&["step", "--harness", "claude-code", "--agents", "2"]);
        launch_of(&step, "0002");
        assert_eq!(step["launches"].as_array().map(Vec::len), Some(1), "{step}");
        assert_eq!(step["not_started"], json!([]), "{step}");

        // A new course that names it says it landed, not that it runs.
        let said = acked(&dir, &["course", "0001-0002"]);
        let line = said.lines().find(|l| l.contains("  0001  "));
        assert!(
            line.is_some_and(|l| l.ends_with(&format!("landed at {at}"))),
            "{said}"
        );
    }

    /// Ticket 0212: a run that waits for its merge is offered again when
    /// what merged sends its pull request round, or on a conflict, with its
    /// line as the reason; not one whose old checks count, nor one that
    /// failed for another reason.
    #[test]
    fn a_waiting_run_is_offered_again_only_to_take_the_base_in() {
        let pair = "opus-5.5 / gpt-6.1-sol";
        let dir = project("round-again", [pair, pair]);
        let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_default();
        let land = "    land: (to: PullRequest, host_checks: true, rerun_on: [\"lock\"], \
                    pr_ready: Some(\"git config --file prs.cfg ready.{branch}\")),\n    session:";
        let ron = ron.replacen("    session:", land, 1);
        let commit = |at: &Path, file: &str, text: &str, subject: &str| {
            fs::write(at.join(file), text).unwrap_or_else(|e| panic!("{e}"));
            git(at, &["add", file]);
            git(at, &["commit", "--quiet", "-m", subject]);
        };
        commit(&dir, "shuyi-crew.ron", &ron, "land");
        let origin = dir.with_file_name("origin.git");
        let origin = origin.to_string_lossy().into_owned();
        git(
            &dir,
            &[
                "init",
                "--quiet",
                "--bare",
                "--initial-branch=main",
                &origin,
            ],
        );
        git(&dir, &["remote", "add", "origin", &origin]);
        git(&dir, &["push", "--quiet", "origin", "main"]);

        let first = first_step(&dir);
        let tree = |item: &str| {
            let at = launch_of(&first, item)["worktree"].clone();
            PathBuf::from(at.as_str().unwrap_or_default())
        };
        let trees = [tree("0001"), tree("0002")];
        let handles = ["--handle", "0001=a1", "--handle", "0002=a2"];
        ok(&dir, &[&["journal", "sessions"], &handles[..]].concat());
        let says = |item: &str, what: &str| {
            let key = format!("ready.t{item}-x");
            git(&dir, &["config", "--file", "prs.cfg", &key, what]);
        };
        for (at, item) in trees.iter().zip(["0001", "0002"]) {
            commit(at, item, "mine\n", item);
            git(at, &["push", "--quiet", "origin", "HEAD"]);
            let end = ["journal", "finish", item, "ended-unfinished"];
            ok(at, &[&end[..], &["--waits", "merge"]].concat());
            says(item, "ready");
        }
        // What `step` offers again, each with why.
        let step = || -> Vec<(String, String)> {
            let said = ok(&dir, &["step", "--harness", "claude-code", "--agents", "2"]);
            let answer: Value =
                serde_json::from_str(said.trim()).unwrap_or_else(|e| panic!("{e}: {said}"));
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let rows = answer["resume"].as_array().into_iter().flatten();
            rows.map(|r| (text(&r["item"]), text(&r["ended"])))
                .collect()
        };
        let merged = |file: &str, subject: &str| {
            commit(&dir, file, "theirs\n", subject);
            git(&dir, &["push", "--quiet", "origin", "main"]);
        };
        assert_eq!(step(), []);

        // A failed check is no reason to take the base in.
        says("0002", "not-ready failed: test");
        assert_eq!(step(), []);
        says("0002", "ready");

        merged("0001", "Theirs (#161)");
        let rows = step();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, "0001");
        let why = "0001: needs a fix: take in the base: #161 changed 0001";
        assert!(rows[0].1.starts_with(why), "{rows:?}");
        assert!(rows[0].1.contains("`shuyi-crew land 0001`"), "{rows:?}");

        // The host sees the conflict the two make.
        says("0001", "not-ready conflict with main in 0001");
        let rows = step();
        let why = "0001: needs a fix: conflict with main in 0001";
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].1.starts_with(why), "{rows:?}");

        // Both, side by side, for a path every check rests on.
        merged("lock", "Bump (#162)");
        let items: Vec<String> = step().into_iter().map(|(item, _)| item).collect();
        assert_eq!(items, ["0001", "0002"]);
    }
}
