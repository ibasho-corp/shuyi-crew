//! Shuyi Crew's own skills keep the rules tickets rest on:
//!
//! - the merge-order rule (ticket 0056): merge order matters when one PR
//!   fixes another's failure, or when two sessions agreed an order, and a
//!   PR that waits on another is a draft until it lands;
//! - the agreed-order draft (ticket 0114): the side of an agreed order
//!   that lands second is a draft whatever its work after the first lands,
//!   and no text says an agreement makes no draft (`FORBIDDEN`);
//! - the in-flight search (ticket 0067): `write-ticket` searches the open
//!   PRs and the ids `next-id` skipped, not only this checkout, and
//!   `work-ticket` checks a failure `main` has too against them before it
//!   is ticketed;
//! - the wait on an overlap (ticket 0076): a named ticket that overlaps
//!   one in flight subscribes and waits instead of asking, its publisher
//!   keeps a `Waited on by:` line and tells each waiter when it lands,
//!   the waiter watches GitHub itself only when no publisher acks, and a
//!   false start announces again;
//! - the merge verdict (ticket 0185): the conductor says a pull request is
//!   ready only on `shuyi-crew pr`, and relays the watcher's lines after a
//!   merge in the same turn;
//! - Nick's standing rules (ticket 0135): `CodeRabbit`'s free plan and no
//!   usage-based pricing, the main chat, a ticket written off the
//!   conductor's chat, a follow-up that is a written ticket, and a rule
//!   given in chat that goes into the repository. `AGENTS.md` is read
//!   for these too;
//! - Nick's versioning rule (ticket 0164): a fix ships in a patch, a
//!   feature in a minor, a breaking change in a major;
//! - the changelog entry (ticket 0206): `work-ticket` sends it to the
//!   ticket's own `changelog/<NNNN>.md`, so two never conflict;
//! - Nick's desktop-first rule (ticket 0164), in `AGENTS.md`: Codex and
//!   Grok Build tickets wait for his word;
//! - a run that only waits isn't messaged (ticket 0205): the announce step
//!   and the conductor name who, the exceptions, and what it is told when
//!   it is resumed;
//! - a conductor leaves other chats alone (ticket 0214): it messages,
//!   holds, resumes and reports on only its own runs, and tells the user
//!   what matters elsewhere;
//! - the course hears a merge by itself (ticket 0134): the watcher does a
//!   landing's bookkeeping, and no text has the conductor type a part of it;
//! - a worker's pull request is its own session's (ticket 0097): the
//!   worker's brief binds it there with Auto-fix on and fixes its events
//!   there, and no text has the conductor bind, monitor or fix one; the
//!   question's card and the waiting line are one in both briefs;
//! - finished items run their CI side by side (ticket 0211), in `AGENTS.md`
//!   and the conduct skill, and this repository's `shuyi-crew.ron` and the
//!   engine's profile say their host runs the checks;
//! - a stress run needs Nick's yes, and has a limit (ticket 0231);
//! - no agent merges a pull request by hand, and nothing arms a merge for
//!   the host to make later: `land` is the only way (ticket 0131).
//!
//! A sentence in a skill is not a guard (`AGENTS.md`, rule 14), so this
//! test is: it fails, naming the file, the phrase and the ticket, when a
//! text loses one or carries a forbidden one.

use std::fs;
use std::path::Path;

const AGENTS: &str = "AGENTS.md";
const WORK_TICKET: &str = ".claude/skills/work-ticket/SKILL.md";
const CONDUCT: &str = "studio/skills/conduct/SKILL.md";
const JOURNAL_EVENTS: &str = "studio/skills/conduct/references/journal-events.md";
const CHATS: &str = "studio/skills/conduct/references/chats.md";
const WORKER_BRIEF: &str = "studio/skills/conduct/references/worker-brief.md";
const WRITE_TICKET: &str = ".claude/skills/write-ticket/SKILL.md";
const OFF_THREAD: &str = "studio/skills/conduct/references/off-thread.md";
/// The step `shuyi-crew announce --step` prints.
const ANNOUNCE_STEP: &str = "crates/shuyi-crew/src/announce_step.md";

/// The rule, word for word in both skills.
const RULE: &str =
    "Merge order matters when one PR fixes another's failure, or when two sessions agreed an order";
/// The agreed-order draft, word for word in the three texts.
const AGREED_DRAFT: &str = "a draft, whatever its work after the first lands";

/// Why a merge-order phrase is kept.
const MERGE_ORDER: &str = "the merge-order rule of ticket 0056";
/// Why an in-flight phrase is kept.
const IN_FLIGHT: &str = "the in-flight search of ticket 0067";
/// Why a wait phrase is kept.
const WAIT: &str = "the wait on an overlap of ticket 0076";
/// Why a phrase of the agreed-order draft is kept, or forbidden.
const AGREED_ORDER: &str = "the agreed-order draft of ticket 0114";
/// Why a phrase of a session's watch on its own merge is kept.
const OWN_MERGE: &str = "the watch on its own merge of ticket 0113";
/// Why a phrase of one of Nick's standing rules is kept.
const STANDING: &str = "Nick's standing rules, ticket 0135,";

/// Nick's versioning rule, word for word in the three texts.
const VERSIONS: &str = "polish and fixes ship in a patch release, features in a minor, breaking \
                        changes in a major";
/// Why the versioning rule is kept.
const RELEASE_KINDS: &str = "Nick's versioning rule, ticket 0164,";
/// Why the desktop-first rule is kept.
const DESKTOP_FIRST: &str = "Nick's desktop-first rule, ticket 0164,";

/// Why a phrase on the runs that only wait is kept.
const WAITING: &str = "the silence toward a run that only waits, ticket 0205,";

/// Why a phrase on the chats that aren't the conductor's is kept.
const OWN_RUNS: &str = "Nick's rule that a conductor leaves other chats alone, ticket 0214,";

/// What the conductor owes is in the journal.
const OWED: &str = "a promise is a journal line, ticket 0136,";

/// Why a phrase on who hears a merge is kept.
const HEARD: &str = "the merge the course hears by itself, ticket 0134,";

/// Why the place of a changelog entry is kept.
const CHANGELOG_ENTRY: &str = "the changelog entry's own file, ticket 0206,";

/// Why a phrase on whose session an item's pull request is bound to is
/// kept, or forbidden.
const OWN_PULL_REQUEST: &str = "a worker's pull request is its own session's, ticket 0097,";

/// Why a course of chats never waits with a background command.
const CHAIN: &str = "the app starts the next chats only on its own notice, ticket 0097,";

/// Why finished items never wait for another's pull request.
const SIDE_BY_SIDE: &str = "Nick's side-by-side rule, ticket 0211,";

/// Why a merge sends no item round again but on its own line.
const ROUND_AGAIN: &str = "a merge restarts only the checks that depend on it, ticket 0212,";

/// Why the limit on a stress run is kept.
const STRESS: &str = "Nick's stress-run rule, ticket 0231,";

/// The stress-run rule, word for word in both texts.
const STRESS_RUN: &str = "**A stress run needs Nick's yes in chat**: many copies of a test at \
                          once, or a busy loop beside one, runs at most 8 copies, and never \
                          while his own work needs the machine.";

/// Why no agent listens for a course's pull request by itself.
const ONE_WATCHER: &str = "the course's one watcher, ticket 0259,";

/// The one sentence of the skills that names a listener: it forbids them.
const NO_LISTENER: &str = "You and your workers never run `gh event listen`, `gh pr checks \
                           --watch` or a loop of your own for a course's merge, and never count \
                           listeners.";

/// Each `(file, phrase, why)` the texts must carry. A phrase matches
/// across line breaks: runs of whitespace compare as one space.
const PHRASES: &[(&str, &str, &str)] = &[
    (
        AGENTS,
        "Finished tickets run their CI side by side: each is pushed and gets its pull request as          soon as it is done, and only the merge keeps an order",
        SIDE_BY_SIDE,
    ),
    (
        CONDUCT,
        "Finished items run their CI side by side: never hold a finished item back for another's          pull request",
        SIDE_BY_SIDE,
    ),
    (
        CONDUCT,
        "**A merge sends an item round again only on its line `needs a fix: take in the base`, \
         or a conflict, never by your own reading of what merged** (ticket 0212)",
        ROUND_AGAIN,
    ),
    (
        ANNOUNCE_STEP,
        "**A run that only waits is sent nothing** (`left_out` with the reason `waiting`)",
        WAITING,
    ),
    (
        ANNOUNCE_STEP,
        "read that branch, write against it and land second",
        WAITING,
    ),
    (
        ANNOUNCE_STEP,
        "before a follow-up or a `[shuyi-landed]`, a peer that only waits is sent nothing, \
         except one that said it waits for your item to land",
        WAITING,
    ),
    (
        CONDUCT,
        "**A run that only waits isn't messaged** (ticket 0205)",
        WAITING,
    ),
    (
        CONDUCT,
        "The exceptions are what only it can act on, and you resume it on purpose: its turn at \
         the land lock, its pull request closed or failing, a conflict it must merge before it \
         can land, a change another run needs in its branch, or the user's word.",
        WAITING,
    ),
    (
        CONDUCT,
        "and so is a run that only waited (ticket 0205): it is told of each overlap still open \
         that names it",
        WAITING,
    ),
    (
        CONDUCT,
        "you message, hold, resume and report on only the runs and sessions you started or your \
         course holds. Another chat of the user's, on this or another project, is left alone, \
         even when it shares the machine.",
        OWN_RUNS,
    ),
    (
        CONDUCT,
        "If something there matters to the user's request, tell the user, who decides.",
        OWN_RUNS,
    ),
    (
        CONDUCT,
        "Two messages may still go out: one the user asks for, and the `[shuyi-landed]` line of \
         step 6.",
        OWN_RUNS,
    ),
    (
        JOURNAL_EVENTS,
        "**isn't messaged by any row below**, unless the event is one only it can act on",
        WAITING,
    ),
    (
        JOURNAL_EVENTS,
        "Tell each of the two runs that is at work",
        WAITING,
    ),
    (AGENTS, STRESS_RUN, STRESS),
    (WORK_TICKET, STRESS_RUN, STRESS),
    (AGENTS, VERSIONS, RELEASE_KINDS),
    (WRITE_TICKET, VERSIONS, RELEASE_KINDS),
    (CONDUCT, VERSIONS, RELEASE_KINDS),
    (
        AGENTS,
        "no Codex or Grok Build ticket is started or holds a release until Nick says so. What \
         already works there stays, and removing it is his call.",
        DESKTOP_FIRST,
    ),
    (
        WORK_TICKET,
        "writes its changelog entry in a file of its own, `changelog/<NNNN>.md`, never in \
         `CHANGELOG.md`",
        CHANGELOG_ENTRY,
    ),
    (WORK_TICKET, RULE, MERGE_ORDER),
    (WORK_TICKET, AGREED_DRAFT, AGREED_ORDER),
    (CONDUCT, AGREED_DRAFT, AGREED_ORDER),
    (ANNOUNCE_STEP, AGREED_DRAFT, AGREED_ORDER),
    (WORK_TICKET, "gh pr create --draft", MERGE_ORDER),
    (WORK_TICKET, "Waits on: #N (builds-on)", MERGE_ORDER),
    (WORK_TICKET, "(fixes: ", MERGE_ORDER),
    (WORK_TICKET, "git merge origin/main", MERGE_ORDER),
    (WORK_TICKET, "gh pr ready", MERGE_ORDER),
    (CONDUCT, RULE, MERGE_ORDER),
    (CONDUCT, "Waits on", MERGE_ORDER),
    (
        WRITE_TICKET,
        "**Search first**, this checkout and the work in flight",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "gh pr list --state open --json number,title,headRefName,files",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "`cargo xtask next-id ticket --dry-run` names on standard error each id it skipped",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "the `[shuyi-intent]` messages this session received",
        IN_FLIGHT,
    ),
    (
        WORK_TICKET,
        "A check that fails on `main` too isn't this ticket's",
        IN_FLIGHT,
    ),
    (WORK_TICKET, "`gh run list --branch main`", IN_FLIGHT),
    (
        WORK_TICKET,
        "One already being fixed is named in the completion notes, not ticketed again",
        IN_FLIGHT,
    ),
    (
        WORK_TICKET,
        "it waits for the tickets it overlaps to land, on its own",
        WAIT,
    ),
    (WORK_TICKET, ": waits for yours to land`", WAIT),
    (WORK_TICKET, ": ack waits`", WAIT),
    (
        WORK_TICKET,
        "Don't poll, and don't ask the user to tell you when it lands",
        WAIT,
    ),
    (
        WORK_TICKET,
        "A new overlap waits again, the same way.",
        WAIT,
    ),
    (
        WORK_TICKET,
        "Else start (step 2) from the new `origin/main`.",
        WAIT,
    ),
    (
        WORK_TICKET,
        "Then, and only then, watch GitHub yourself",
        WAIT,
    ),
    (
        WORK_TICKET,
        "`cargo xtask tickets wait-landed <ids> --interval 900` in the background",
        WAIT,
    ),
    (WORK_TICKET, "waits on <ids>: its files are on hold", WAIT),
    (
        WORK_TICKET,
        "runs step 2's *Tell the other sessions* again in full",
        WAIT,
    ),
    (WORK_TICKET, "told the peers again", WAIT),
    (WORK_TICKET, "`Waited on by:", WAIT),
    (
        WORK_TICKET,
        "every PR, waiter or not (ticket 0113): `cargo xtask tickets watch-own <your id>` in the \
         background",
        OWN_MERGE,
    ),
    (
        WORK_TICKET,
        "to every session you told (step 2's `tell` list and every peer you agreed with), not \
         only the `Waited on by:` ones",
        OWN_MERGE,
    ),
    (
        WORK_TICKET,
        "It answers no `[shuyi-intent]`, and no `[shuyi-reply]` that asks nothing.",
        OWN_MERGE,
    ),
    (
        WORK_TICKET,
        "take that peer off the sessions you keep telling",
        OWN_MERGE,
    ),
    (
        WORK_TICKET,
        "`[shuyi-landed] <your id> merged <merge commit>`",
        WAIT,
    ),
    (WORK_TICKET, "`[shuyi-landed] <your id> dropped`", WAIT),
    (CONDUCT, "A worker that waits on an overlap", WAIT),
    (CONDUCT, "don't start a second worker on its item", WAIT),
    (CONDUCT, "`Waited on by:` line", WAIT),
    (AGENTS, "never usage-based pricing for any tool", STANDING),
    (AGENTS, "flat per seat", STANDING),
    (AGENTS, "post `@coderabbitai review` once", STANDING),
    (AGENTS, "Never post `@coderabbitai resume`", STANDING),
    (
        WORK_TICKET,
        "post `@coderabbitai review`, once. Never `resume`",
        STANDING,
    ),
    (
        AGENTS,
        "**Main chat** is Nick's word for the conductor: the chat that runs a course with the \
         `conduct` skill.",
        STANDING,
    ),
    (
        CONDUCT,
        "The user may call this chat the \"main chat\": it means the conductor.",
        STANDING,
    ),
    (
        WRITE_TICKET,
        "**A conductor never follows this skill in its own chat**: it starts a sub-agent that does",
        STANDING,
    ),
    (
        WORK_TICKET,
        "Always a `Follow-ups:` line, each item starting with a written ticket's id",
        STANDING,
    ),
    (
        AGENTS,
        "A standing rule Nick gives in chat is work too: it goes into the repository by a \
         ticket, to a check, a hook, a mod or guarded text, in that order, and never only into \
         an agent's memory",
        STANDING,
    ),
    (
        CONDUCT,
        "**A standing rule the user gives in chat is work too** (ticket 0135): it goes into the \
         repository by a ticket, written off the thread as above, to a check, a hook, a mod or \
         guarded text, in that order, and never only into an agent's memory.",
        STANDING,
    ),
    (
        WORK_TICKET,
        "A standing rule Nick gives in chat is work too: write its ticket with `write-ticket`, \
         or tell your conductor, and never keep it only in an agent's memory",
        STANDING,
    ),
    (
        CONDUCT,
        "**The course's watcher hears the merge, and you run nothing for one** (ticket 0134)",
        HEARD,
    ),
    (
        CONDUCT,
        "A worker's session needn't be alive for it.",
        HEARD,
    ),
    (
        JOURNAL_EVENTS,
        "**You run nothing for a merge** (0134)",
        HEARD,
    ),
    (
        JOURNAL_EVENTS,
        "| `pull-request-closed` (the host closed an item's pull request unmerged; ticket 0134) |",
        HEARD,
    ),
    (
        WORKER_BRIEF,
        "after you open it, read its status; it must be bound to this session, yours, with \
         Auto-fix on. Its CI and review events come to you, and you fix them here",
        OWN_PULL_REQUEST,
    ),
    (
        WORKER_BRIEF,
        "Never bind it to another session, and never hand an event to the conductor: it gets \
         your hand-back and nothing else.",
        OWN_PULL_REQUEST,
    ),
    (
        CONDUCT,
        "you never fix an item's pull request",
        OWN_PULL_REQUEST,
    ),
    (
        CONDUCT,
        "You call no pull-request binding or monitor tool for one.",
        OWN_PULL_REQUEST,
    ),
    (
        CHATS,
        "run no background command, no watcher, no Monitor, and send yourself no schedule",
        CHAIN,
    ),
    (
        CHATS,
        "start no sub-agent: its end is a turn of its own",
        CHAIN,
    ),
    (CHATS, "every command runs in the foreground", CHAIN),
    (
        CHATS,
        "**Shuyi Crew watches the course by itself**",
        "a course of chats is watched live, ticket 0258,",
    ),
    (CHATS, "and still run no background command yourself", CHAIN),
    (
        CHATS,
        "**One call: `shuyi-crew watch --now --prose`**",
        CHAIN,
    ),
    (
        CHATS,
        "Respect the app's rule, and never work around it",
        "a refused start, ticket 0097,",
    ),
    (
        CHATS,
        "It never stalls the course in silence, and it is never worked around",
        "a refused start, ticket 0097,",
    ),
    (
        CHATS,
        "A worker's chat waits for its own checks and its own merge",
        CHAIN,
    ),
    (
        WORKER_BRIEF,
        "every turn of it shows the same card again and ends on that same line alone",
        "the waiting line, ticket 0097,",
    ),
    (
        CONDUCT,
        "An ended turn is never a finished item",
        "the desktop app's wake, ticket 0097,",
    ),
    (
        WORK_TICKET,
        "A conductor's worker runs none and leaves its pull request to the course's watcher",
        HEARD,
    ),
    (
        CONDUCT,
        "When you tell the user you will do something later, run `shuyi-crew journal owe",
        OWED,
    ),
    (
        CONDUCT,
        "Never save a promise only to memory or leave it only in the chat",
        OWED,
    ),
    (CONDUCT, "journal owe --kept E<n>` in the same turn", OWED),
    (
        CONDUCT,
        "you never write one to say that something is still owed",
        OWED,
    ),
    (
        JOURNAL_EVENTS,
        "in the same turn, never only a memory note: it writes the `owed` line",
        OWED,
    ),
    (
        JOURNAL_EVENTS,
        "Do what is owed, then `shuyi-crew journal owe --kept E<n>` in the same turn",
        OWED,
    ),
    (
        CONDUCT,
        "**That one watcher hears every open pull request of the course by itself**",
        ONE_WATCHER,
    ),
    (
        CONDUCT,
        "on another host only what `land.pr_state` and `land.pr_wait` tell it (with neither \
         named, none there is watched)",
        ONE_WATCHER,
    ),
    (CONDUCT, NO_LISTENER, ONE_WATCHER),
    (
        CONDUCT,
        "A worker still waits for its own checks before it hands back",
        ONE_WATCHER,
    ),
    (
        CONDUCT,
        "joins in the turn it is opened: `shuyi-crew pr --add <number>`",
        ONE_WATCHER,
    ),
    (
        CONDUCT,
        "**When the `Stop` hook holds your turn**, run the command it gives, and nothing else",
        ONE_WATCHER,
    ),
    (
        CONDUCT,
        "A line that says `merged` ends the ask: never offer it again",
        ONE_WATCHER,
    ),
    (
        WRITE_TICKET,
        "in the turn it is opened, `shuyi-crew pr --add <number>` has the course watch it",
        ONE_WATCHER,
    ),
    (
        OFF_THREAD,
        "whoever opens it runs `shuyi-crew pr --add <number>` in the same turn",
        ONE_WATCHER,
    ),
    (
        JOURNAL_EVENTS,
        "| `pull-request-changed`, \"… conflicts with `main`.\" (ticket 0255) |",
        ONE_WATCHER,
    ),
    (
        JOURNAL_EVENTS,
        "| `pull-request-changed`, \"A check failed on …\" (ticket 0255) |",
        ONE_WATCHER,
    ),
    (
        JOURNAL_EVENTS,
        "| `pull-request-changed`, all checks finished (ticket 0255) |",
        ONE_WATCHER,
    ),
    (
        JOURNAL_EVENTS,
        "Tell the user once for each reason, in the line's own words",
        ONE_WATCHER,
    ),
    (
        JOURNAL_EVENTS,
        "| The watcher ended on \"A newer `shuyi-crew watch` of this clone took over from this \
         one.\" (ticket 0255) |",
        ONE_WATCHER,
    ),
];

/// Each `(file, phrase, why)` a text must not carry: the rule that an
/// agreement leaves no draft, which ticket 0114 took back. Matched like
/// `PHRASES`, without regard to case.
const FORBIDDEN: &[(&str, &str, &str)] = &[
    (WORK_TICKET, "makes no draft", AGREED_ORDER),
    (WORK_TICKET, "no draft is needed", AGREED_ORDER),
    (WORK_TICKET, "no draft is made", AGREED_ORDER),
    (WORK_TICKET, "needs no draft", AGREED_ORDER),
    (
        WORK_TICKET,
        "Merge order matters only when one PR fixes another's failure",
        AGREED_ORDER,
    ),
    (CONDUCT, "makes no draft", AGREED_ORDER),
    (CONDUCT, "no draft is needed", AGREED_ORDER),
    (CONDUCT, "no draft is made", AGREED_ORDER),
    (CONDUCT, "needs no draft", AGREED_ORDER),
    (
        CONDUCT,
        "Merge order matters only when one PR fixes another's failure",
        AGREED_ORDER,
    ),
    (ANNOUNCE_STEP, "makes no draft", AGREED_ORDER),
    (ANNOUNCE_STEP, "no draft is needed", AGREED_ORDER),
    (ANNOUNCE_STEP, "no draft is made", AGREED_ORDER),
    (ANNOUNCE_STEP, "needs no draft", AGREED_ORDER),
    (CONDUCT, "journal finish <item> landed", HEARD),
    (CONDUCT, "Told of a merge, run", HEARD),
    (CONDUCT, "`shuyi-crew release --holder", HEARD),
    (CONDUCT, "git worktree remove", HEARD),
    (CONDUCT, "git branch -d", HEARD),
    (CONDUCT, "gh pr view", HEARD),
    (CONDUCT, "ccd_pr__bind_pr", OWN_PULL_REQUEST),
    (CONDUCT, "ccd_pr__set_monitor", OWN_PULL_REQUEST),
    (JOURNAL_EVENTS, "ccd_pr__bind_pr", OWN_PULL_REQUEST),
    (JOURNAL_EVENTS, "ccd_pr__set_monitor", OWN_PULL_REQUEST),
    (CHATS, "--until-event", CHAIN),
    (CHATS, "in the background", CHAIN),
    (CHATS, "in your background", CHAIN),
    (CHATS, "run_in_background", CHAIN),
    (JOURNAL_EVENTS, "Told of a merge, run", HEARD),
    (JOURNAL_EVENTS, "git worktree remove", HEARD),
    (JOURNAL_EVENTS, "git branch -d", HEARD),
];

/// Collapses every run of whitespace to one space, so a phrase matches a
/// wrapped paragraph.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One message per `(phrase, why)` of `phrases` that `text` lacks, each
/// naming the file, the phrase and the ticket that keeps it.
fn missing(file: &str, text: &str, phrases: &[(&str, &str)]) -> Vec<String> {
    let text = squash(text);
    phrases
        .iter()
        .filter(|(phrase, _)| !text.contains(&squash(phrase)))
        .map(|(phrase, why)| {
            format!(
                "{file} no longer says \"{phrase}\": {why} keeps it there (xtask/tests/skills.rs)"
            )
        })
        .collect()
}

/// One message per `(phrase, why)` of `phrases` that `text` carries, each
/// naming the file, the phrase and the ticket that forbids it.
fn forbidden(file: &str, text: &str, phrases: &[(&str, &str)]) -> Vec<String> {
    let text = squash(text).to_lowercase();
    phrases
        .iter()
        .filter(|(phrase, _)| text.contains(&squash(phrase).to_lowercase()))
        .map(|(phrase, why)| {
            format!("{file} says \"{phrase}\": {why} forbids it (xtask/tests/skills.rs)")
        })
        .collect()
}

/// The `(phrase, why)` pairs of `list` for `file`.
fn of<'a>(list: &[(&str, &'a str, &'a str)], file: &str) -> Vec<(&'a str, &'a str)> {
    list.iter()
        .filter(|(f, _, _)| *f == file)
        .map(|(_, p, why)| (*p, *why))
        .collect()
}

#[test]
fn the_skills_keep_the_rules_tickets_rest_on() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut failures = Vec::new();
    for file in [
        AGENTS,
        WORK_TICKET,
        CONDUCT,
        JOURNAL_EVENTS,
        WORKER_BRIEF,
        CHATS,
        WRITE_TICKET,
        OFF_THREAD,
        ANNOUNCE_STEP,
    ] {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        failures.extend(missing(file, &text, &of(PHRASES, file)));
        failures.extend(forbidden(file, &text, &of(FORBIDDEN, file)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The conduct skill sends a course of chats to its own page before it
/// says anything of a watcher or a background command, and so do the pages
/// that name them (ticket 0097).
#[test]
fn a_course_of_chats_is_sent_to_its_own_page_first() {
    let page = "chats.md";
    // On its own notice the app starts a chat only in a worktree it makes
    // itself (ticket 0097): the page passes one no folder.
    let chats = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(CHATS);
    let chats = fs::read_to_string(&chats).unwrap_or_else(|e| panic!("{CHATS}: {e}"));
    assert!(chats.contains("- `use_worktree` true and `branch_name`"));
    assert_eq!(chats.matches("`cwd`").count(), 1, "{CHATS} names a `cwd`");
    assert!(chats.contains("Pass no `cwd`"));
    assert!(
        chats.contains("--chats"),
        "{CHATS}'s course has no `--chats`"
    );
    // The user is told a chat may take another ticket, before it does
    // (ticket 0238).
    let words = squash(&chats);
    assert!(words.contains("may go on to another ticket itself"));
    assert!(words.contains("`shuyi-crew next <item>`"));
    for file in [
        CONDUCT,
        "studio/skills/conduct/references/course.md",
        "studio/skills/conduct/references/off-thread.md",
    ] {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(file);
        let text = fs::read_to_string(&at).unwrap_or_else(|e| panic!("{file}: {e}"));
        let sent = text
            .find(page)
            .unwrap_or_else(|| panic!("{file} never names {page}"));
        for word in ["--until-event", "in the background", "the watcher in"] {
            let first = text.find(word).unwrap_or(text.len());
            assert!(sent < first, "{file}: `{word}` comes before {page}");
        }
    }
}

/// The card a worker shows its question with, and the line it ends on, are
/// one in the brief Shuyi Crew writes and in the page that says what it
/// holds (ticket 0097).
#[test]
fn the_questions_card_and_the_waiting_line_are_one_in_both_briefs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for file in ["crates/shuyi-crew/src/conduct.rs", WORKER_BRIEF] {
        let text = squash(
            &fs::read_to_string(root.join(file))
                .unwrap_or_else(|e| panic!("{file} can't be read: {e}")),
        );
        for words in [
            "mcp__ccd_turn__wrap_up",
            "I'm waiting for your answer in this chat.",
        ] {
            assert!(text.contains(words), "{file} no longer says \"{words}\"");
        }
    }
}

#[test]
fn a_missing_phrase_is_named_with_its_file_and_the_ticket() {
    let text = "Merge order matters when one PR\n   fixes another's failure, or when two \
                sessions agreed an order.\nOpen it with `gh pr create --draft`.";
    let found = missing(
        "skill.md",
        text,
        &[
            (RULE, MERGE_ORDER),
            ("gh pr create --draft", MERGE_ORDER),
            ("gh pr ready", MERGE_ORDER),
        ],
    );
    assert_eq!(
        found,
        vec![
            "skill.md no longer says \"gh pr ready\": the merge-order rule of ticket 0056 \
             keeps it there (xtask/tests/skills.rs)"
                .to_owned()
        ]
    );
}

/// Each standing rule's phrase, taken out of its own file's text, is
/// named with the file and ticket 0135.
#[test]
fn a_standing_rule_removed_is_named_with_its_file_and_0135() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let standing: Vec<_> = PHRASES.iter().filter(|(_, _, w)| *w == STANDING).collect();
    assert_eq!(standing.len(), 12);
    for (file, phrase, why) in standing {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0135"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Each of ticket 0164's phrases, taken out of its own file's text, is
/// named with the file and the ticket.
#[test]
fn a_rule_of_0164_removed_is_named_with_its_file_and_the_ticket() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES
        .iter()
        .filter(|(_, _, why)| [RELEASE_KINDS, DESKTOP_FIRST].contains(why))
        .collect();
    assert_eq!(kept.len(), 4);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0164"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Each of ticket 0205's phrases, taken out of its own file's text, is
/// named with the file and the ticket.
#[test]
fn a_rule_of_0205_removed_is_named_with_its_file_and_the_ticket() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES.iter().filter(|(_, _, w)| *w == WAITING).collect();
    assert_eq!(kept.len(), 8);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0205"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Each sentence of ticket 0136 (a promise is a journal line, never only a
/// memory note), taken out, is named with its file and the ticket.
#[test]
fn a_sentence_of_0136_removed_is_named_with_its_file_and_the_ticket() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES.iter().filter(|(_, _, w)| *w == OWED).collect();
    assert_eq!(kept.len(), 6);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0136"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Each part of ticket 0214's rule (the rule, what to do instead, the two
/// exceptions), taken out of the skill, is named with the file and the
/// ticket.
#[test]
fn a_rule_of_0214_removed_is_named_with_its_file_and_the_ticket() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES.iter().filter(|(_, _, w)| *w == OWN_RUNS).collect();
    assert_eq!(kept.len(), 3);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0214"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Either sentence of ticket 0211's rule, taken out of its own file's text,
/// is named with the file and the ticket.
#[test]
fn a_rule_of_0211_removed_is_named_with_its_file_and_the_ticket() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES
        .iter()
        .filter(|(_, _, w)| *w == SIDE_BY_SIDE)
        .collect();
    assert_eq!(kept.len(), 2);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}: {phrase}");
        for part in [*file, *phrase, "0211"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// Ticket 0212's sentence, taken out of the conduct skill, is named with
/// the file and the ticket.
#[test]
fn the_round_again_rule_removed_is_named_with_its_file_and_0212() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES
        .iter()
        .filter(|(_, _, w)| *w == ROUND_AGAIN)
        .collect();
    assert_eq!(kept.len(), 1);
    let (file, phrase, why) = kept[0];
    let text =
        fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
    let without = squash(&text).replace(&squash(phrase), "");
    let found = missing(file, &without, &[(phrase, why)]);
    assert_eq!(found.len(), 1, "{file}");
    for part in [*file, "0212"] {
        assert!(found[0].contains(part), "{part} not in {}", found[0]);
    }
}

/// The stress-run rule, taken out of either text, is named with the file
/// and the ticket.
#[test]
fn the_stress_rule_removed_is_named_with_its_file_and_0231() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let kept: Vec<_> = PHRASES.iter().filter(|(_, _, w)| *w == STRESS).collect();
    assert_eq!(kept.len(), 2);
    for (file, phrase, why) in kept {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let without = squash(&text).replace(&squash(phrase), "");
        let found = missing(file, &without, &[(phrase, why)]);
        assert_eq!(found.len(), 1, "{file}");
        for part in [*file, "0231"] {
            assert!(found[0].contains(part), "{part} not in {}", found[0]);
        }
    }
}

/// The two projects that land side by side still say so (ticket 0211):
/// without the field their finished items queue one behind another again.
#[test]
fn this_repository_and_the_engines_profile_say_their_host_runs_the_checks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for file in ["shuyi-crew.ron", "docs/profiles/shuyi-engine.ron"] {
        let text = fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(
            text.lines().any(|l| l.trim() == "host_checks: true,"),
            "{file} no longer has `host_checks: true`: {SIDE_BY_SIDE} keeps it there"
        );
    }
}

/// The files under `dir` with extension `ext`, at any depth.
fn files_under(dir: &Path, ext: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        if path.is_dir() {
            found.extend(files_under(&path, ext));
        } else if path.extension().is_some_and(|e| e == ext) {
            found.push(path);
        }
    }
    found
}

/// `land` is the only way an agent merges (ticket 0131): no skill or brief
/// names the host's merge command, no profile arms a merge for later, and
/// the engine's leaves the merge to its user.
#[test]
fn no_skill_or_brief_merges_by_hand_and_no_profile_arms_a_merge() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: &Path| {
        fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let mut agents: Vec<_> = [".claude/skills", "studio/skills"]
        .iter()
        .flat_map(|dir| files_under(&root.join(dir), "md"))
        .collect();
    assert!(agents.len() > 5, "{agents:?}");
    // The brief `step` writes, and the announce step.
    agents.push(root.join("crates/shuyi-crew/src/conduct.rs"));
    agents.push(root.join(ANNOUNCE_STEP));
    agents.push(root.join(AGENTS));
    for path in agents {
        let text = squash(&read(&path));
        assert!(
            !text.contains("gh pr merge"),
            "{} names `gh pr merge`: `shuyi-crew land` is the only way an agent merges (0131)",
            path.display()
        );
    }
    let mut profiles = files_under(&root.join("docs/profiles"), "ron");
    profiles.push(root.join("shuyi-crew.ron"));
    assert!(profiles.len() > 1, "{profiles:?}");
    for path in profiles {
        let text = read(&path);
        assert!(
            !text.contains("--auto"),
            "{} arms a merge for the host to make later (0131)",
            path.display()
        );
    }
    // This repository's own (ticket 0132): a plain merge of the commit
    // `land` judged.
    let own = read(&root.join("shuyi-crew.ron"));
    assert!(
        own.lines().any(|l| l.trim()
            == "merge: Some(\"gh pr merge {branch} --squash --match-head-commit {head}\"),"),
        "shuyi-crew.ron no longer merges the commit `land` judged, now (0132)"
    );
    // Nobody is told that Nick merges each pull request.
    for file in [AGENTS, WORK_TICKET] {
        let text = squash(&read(&root.join(file)));
        for old in [
            "so Nick merges",
            "user merges whatever",
            "the user merges them",
        ] {
            assert!(
                !text.contains(old),
                "{file} says \"{old}\": `land` merges (0132)"
            );
        }
    }
    // An agent told nothing of the mark would hold its own merges.
    for file in [AGENTS, WORK_TICKET, "docs/shuyi-crew-ron.md"] {
        assert!(
            read(&root.join(file)).contains(xtask::tickets::feedback::MARK),
            "{file} no longer has the line an agent ends its comments with (0132)"
        );
    }
    let engine = read(&root.join("docs/profiles/shuyi-engine.ron"));
    assert!(
        !engine.lines().any(|l| l.trim().starts_with("merge:")),
        "Shuyi Engine's profile names `land.merge`: that is its owner's call (0131)"
    );
}

/// What starts or tracks a listener for a pull request, named in `text`
/// outside the one sentence that forbids it.
fn listens(text: &str) -> Vec<&'static str> {
    let text = squash(text).replace(&squash(NO_LISTENER), "");
    ["gh event listen", "gh pr checks", "listener"]
        .into_iter()
        .filter(|word| text.contains(word))
        .collect()
}

/// No skill has an agent start or track a listener for a course's pull
/// request: the course's one watcher hears it (ticket 0259).
#[test]
fn no_skill_has_an_agent_listen_for_a_pull_request() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let skills: Vec<_> = [".claude/skills", "studio/skills"]
        .iter()
        .flat_map(|dir| files_under(&root.join(dir), "md"))
        .collect();
    assert!(skills.len() > 5, "{skills:?}");
    for path in skills {
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let found = listens(&text);
        assert!(
            found.is_empty(),
            "{} names {found:?}: {ONE_WATCHER} forbids it (xtask/tests/skills.rs)",
            path.display()
        );
    }
}

/// Such a line put back in the conduct skill is found, beside the sentence
/// that forbids it.
#[test]
fn a_listener_put_back_in_a_skill_is_found() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(CONDUCT);
    let text = fs::read_to_string(at).unwrap_or_else(|e| panic!("{CONDUCT}: {e}"));
    assert_eq!(listens(&text), Vec::<&str>::new());
    for (line, word) in [
        (
            "Start `gh event\n   listen --resource <url>` for each.",
            "gh event listen",
        ),
        ("Run `gh pr checks <n> --watch`.", "gh pr checks"),
        ("Count your listeners first.", "listener"),
    ] {
        assert_eq!(listens(&format!("{text}\n{line}\n")), vec![word]);
    }
}

/// `work-ticket` without the place of the entry is named, with 0206.
#[test]
fn the_changelog_entrys_place_removed_is_named_with_its_file_and_0206() {
    let kept: Vec<_> = PHRASES
        .iter()
        .filter(|(_, _, why)| *why == CHANGELOG_ENTRY)
        .collect();
    assert_eq!(kept.len(), 1);
    let (file, phrase, why) = kept[0];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    let without = squash(&text).replace(&squash(phrase), "");
    let found = missing(file, &without, &[(phrase, why)]);
    assert_eq!(found.len(), 1);
    for part in [WORK_TICKET, "0206"] {
        assert!(found[0].contains(part), "{part} not in {}", found[0]);
    }
}

#[test]
fn a_forbidden_phrase_is_named_with_its_file_and_the_ticket() {
    let text = "On a me too, the second is a draft.\n   An agreement that leaves neither \
                side such work makes\n   no draft.";
    let found = forbidden(
        "skill.md",
        text,
        &[
            ("makes no draft", AGREED_ORDER),
            ("needs no draft", AGREED_ORDER),
        ],
    );
    assert_eq!(
        found,
        vec![
            "skill.md says \"makes no draft\": the agreed-order draft of ticket 0114 forbids it \
             (xtask/tests/skills.rs)"
                .to_owned()
        ]
    );
}

/// The rules of ticket 0185, each on a page of the conduct skill.
const VERDICT: [(&str, &str); 10] = [
    (
        CONDUCT,
        "run `shuyi-crew pr <item>` in the same turn, right before the message, and say it only on `ready`",
    ),
    (
        CONDUCT,
        "Never judge it from checks, comments or reviews you read yourself, nor from an earlier answer",
    ),
    (CONDUCT, "withdraw the ask in one line"),
    // Ticket 0304: the pane has the ask where it draws.
    (
        CONDUCT,
        "say nothing of it unasked, unless its line says to tell the user",
    ),
    (
        CONDUCT,
        "Tell the user each of them **in the same turn**, unasked, \"still ready\" too",
    ),
    (
        CONDUCT,
        "those lines are a fresh verdict, so run no `pr` for them",
    ),
    (
        CONDUCT,
        "the lines of your first `status` or `step` after a compaction or a restart",
    ),
    (CONDUCT, "Its checks ran before #161 and did not run again."),
    (
        EVENTS,
        "| `pull-requests` (the watcher answered for the course's open pull requests; ticket 0185) |",
    ),
    (EVENTS, "Tell the user each line in the same turn"),
];

/// The conduct skill's page on each event.
const EVENTS: &str = "studio/skills/conduct/references/journal-events.md";

#[test]
fn the_conductor_says_ready_only_on_crews_verdict_and_relays_a_merges_lines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (file, phrase) in VERDICT {
        let text = fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let lost = missing(file, &text, &[(phrase, "ticket 0185")]);
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }
}
