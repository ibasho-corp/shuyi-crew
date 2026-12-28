//! The conductor's rule for a `conflict` event, as the conduct skill's
//! journal-event table states it (`studio/skills/conduct/references/
//! journal-events.md`, tickets 3708 and 0019), for a conductor and the
//! tests that stand in for one; and a worker's brief and launch prompt,
//! which `shuyi-crew step` writes and prints with each launch (ticket
//! 0102).

use serde_json::Value;

use crate::harness::Launch;
use serde::{Deserialize, Serialize};

/// An item a speculative start was scored against, and the resources the
/// pair shares (ticket 0125): `path:<path>` for a file, else the
/// resource's id. Empty when the score came from what else the pair
/// shares (a word), not a resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoredAgainst {
    /// The item.
    pub item: String,
    /// The resources the two share.
    #[serde(default)]
    pub resources: Vec<String>,
}

/// Where a worker works: its item's start, worktree and branch.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    /// The item.
    pub item: &'a str,
    /// Its `start` event.
    pub start: &'a str,
    /// The worktree's root.
    pub worktree: &'a str,
    /// The branch.
    pub branch: &'a str,
    /// The file its report goes in, a full path outside every worktree
    /// (ticket 0137): `land` refuses a worktree with an untracked file.
    pub report: &'a str,
    /// What it was scored against, when it was started as speculative
    /// (ticket 0125); empty for a clean item.
    pub scored_against: &'a [ScoredAgainst],
    /// The `main` it lands on, which it merges when told (`origin/main`
    /// for a project landing by pull request).
    pub main: &'a str,
    /// For a run a fresh worker takes over, how its last session ended
    /// (ticket 0142); `None` for a run's first worker.
    pub ended: Option<&'a str>,
    /// The branch was given as the item joined the course (ticket 0120):
    /// it already carries the item.
    pub given: Option<Given>,
    /// The project lands by pull request (`land.to: PullRequest`), where
    /// `land`'s exit 0 is a push for the pull request, not a merge (ticket
    /// 0175); `false` for one that lands on its local main.
    pub pull_request: bool,
    /// Its host runs the checks (`land.host_checks`), so items land side by
    /// side and no worker waits for the land lock (ticket 0211). Only with
    /// `pull_request`.
    pub side_by_side: bool,
    /// `land` merges the pull request once it is ready (`land.merge`,
    /// ticket 0131). Only with `pull_request`.
    pub merges: bool,
}

/// A branch given for an item as it joined the course (ticket 0120).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given {
    /// Its open pull request, if it has one.
    pub pr: Option<u64>,
}

/// The brief's line for a branch given as the item joined the course
/// (ticket 0120), `pr` its open pull request: the worker works and pushes
/// there, and opens no second pull request.
fn given_line(branch: &str, pr: Option<u64>) -> String {
    let pr = match pr {
        Some(n) => format!(
            "its pull request is #{n}: `land` pushes there, so open no other pull request, \
             and give #{n} the `work-ticket` skill's title and body"
        ),
        None => "it has no pull request yet: open one from it as the `work-ticket` skill says"
            .to_owned(),
    };
    format!(
        "- **Your branch was given:** `{branch}` already carries your item. Work, commit and \
         push on it, never on a new branch; {pr}."
    )
}

/// `items` and what each shares with the item: `` `0042` on `a.rs`,
/// `b.rs` ``, a `path:` resource as its path; `` `0042` (on no shared
/// resource: the score is from what else the two share) `` when none.
pub fn scored_list(items: &[ScoredAgainst]) -> String {
    items
        .iter()
        .map(|a| {
            if a.resources.is_empty() {
                format!(
                    "`{}` (on no shared resource: the score is from what else the two share)",
                    a.item
                )
            } else {
                format!("`{}` on {}", a.item, resources_list(&a.resources))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// `resources`, each in backticks, a `path:` one as its path.
pub fn resources_list(resources: &[String]) -> String {
    resources
        .iter()
        .map(|r| format!("`{}`", r.strip_prefix("path:").unwrap_or(r)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The line a speculative item's brief and `context` give it (ticket
/// 0125), `None` for a clean item: what it was scored against, that
/// those may land first, to keep its changes there small, and to merge
/// main when told one landed. It lands when it passes, before or after
/// them: nothing holds it.
/// `main` is the `main` the item lands on (`origin/main` for a project
/// landing by pull request), which it merges.
pub fn scored_line(items: &[ScoredAgainst], main: &str) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    Some(format!(
        "- **Speculative:** you were scored against {}. Those items may land first: keep \
         your changes to those files small and in few places. When told one of them landed, \
         merge `{main}` then (`git merge {main}`) and rerun the checks. You \
         land when you pass, before or after them; `land` merges the new main and reruns the \
         checks either way.",
        scored_list(items),
    ))
}

/// The line of a brief whose worker takes a run over (ticket 0142): the
/// session before it ended (`ended`, as the journal has it) with the
/// start open, at a compaction, a limit or a hand-back. It goes on from
/// the progress note and the branch, and redoes nothing committed.
pub fn take_over_line(ended: &str, main: &str) -> String {
    format!(
        "- **You take this run over.** The session before you ended ({ended}) with the work \
         unfinished; its start, branch, worktree and claims are yours now. Before anything \
         else after your pack, read the ticket's `## Progress` and the branch's own commits \
         (`git log {main}..HEAD`), and `git status` for what it left uncommitted. Go on from \
         there: redo nothing already committed, and announce again only if you edit a file \
         the note doesn't name."
    )
}

/// A worker's launch prompt (ticket 0102): the typed skill command and
/// the file its brief is in, on one line (ticket 0122). Every word of it
/// is written out in the conductor's turn, so the brief, the data line
/// first after the command, goes in the file.
pub fn worker_prompt(item: &str, brief: &str) -> String {
    format!(
        "/work-ticket {item}: your brief, from your conductor, is the file `{brief}`: read it \
         whole before anything else, and follow it."
    )
}

/// The launch prompt of a worker in a chat of its own (ticket 0097): the
/// app makes its folder, so it says first which one it is in, and Crew
/// writes that into its brief and names the file. It holds no path, so a
/// wave of launches fits in the prose's bound.
pub fn chat_prompt(item: &str) -> String {
    format!(
        "/work-ticket {item}: first run `shuyi-crew journal start {item}` in the folder you are \
         in, then follow the brief it names."
    )
}

/// The worker's brief's line on its failures (ticket 0122).
const RESOLVE_FIRST: &str = "- **Resolve first:** a failure is yours to resolve where it happens (a \
     failing check or test, a failed landing step, your pull request's CI and review comments), \
     and wakes nobody. It reaches the conductor only when the conductor or the user must act: a \
     decision or setup that is the user's (asked in your own session), a blocking `problem`, or \
     an item you hand back.";

/// The desktop app's tool a worker in a session of its own shows its
/// question with (ticket 0097): a card with a button for each answer, whose
/// click sends that answer as the user's own message.
pub const QUESTION_CARD: &str = "mcp__ccd_turn__wrap_up";

/// What such a worker ends its asking turn on (ticket 0097): the desktop
/// app quotes a session's last message in the chat that started it, beside
/// the question's card, and the conductor's chat holds no more of it.
pub const WAITING_LINE: &str = "I'm waiting for your answer in this chat.";

/// The worker's brief's line on whose session its pull request is bound
/// to (ticket 0097; Nick, 2026-12-20).
const YOUR_PULL_REQUEST: &str = "- **This pull request is yours**, when this chat is a session of \
     its own (a chat of the desktop app, not a sub-agent of your conductor's). After you open it, \
     read its status (`mcp__ccd_pr__get_status`); it must be bound to this session, yours \
     (`mcp__ccd_pr__bind_pr`), with Auto-fix on (`mcp__ccd_pr__set_monitor`). Its CI and review \
     events come to you, and you fix them here, after you ended too: an event wakes this session. \
     Never bind it to another session, and never hand an event to the conductor: it gets your \
     hand-back and nothing else. In a sub-agent those tools act on your conductor's chat, which \
     relays an event to you in one line; the fix is still yours.";

/// The worker's brief's line on waiting for its merge (ticket 0097): the
/// conductor of chats runs no watcher, as the desktop app starts the next
/// chats only on its notice that one ended a turn, so the worker's own chat
/// waits, in its own background, and its ending turn is that notice.
fn chat_waits_line(item: &str) -> String {
    format!(
        "- **In a chat of your own you wait for the merge too** (a chat of the desktop app, not \
         a sub-agent; ticket 0097): your conductor runs nothing that would hear it, and is \
         continued only when a turn of yours ends. Wait for the checks and for the merge in \
         your background, and end your turn meanwhile. Once the checks are green and that \
         `finish` is journaled, start `shuyi-crew pr {item} --wait` in your background and end \
         the turn on your hand-back. Its exit wakes you with one word. `merged`: end on one \
         line saying so, and journal nothing (the next line says when to ask for another item \
         first). `closed without merging`: say so in one line, for \
         the user to decide. If an event brings you back first (a failed check, a conflict, a \
         review), fix it, land again, `finish` the same way and wait again. Send your conductor \
         no message at any point: your ended turn is what it hears."
    )
}

/// The line a worker's brief ends on in a course of chats, on the item its
/// chat takes next (ticket 0238), and in no other brief: a chat that handed
/// in fills its own place, which the app would leave empty until every
/// other chat has stopped.
#[must_use]
pub fn next_line(item: &str, pull_request: bool) -> String {
    let when = if pull_request {
        "once that `finish` is journaled and `pr --wait` runs in your background, and again when \
         it says `merged` while you work no other item"
    } else {
        "once your item is journaled `landed`"
    };
    format!(
        "- **Then ask for your next item** (ticket 0238): {when}, run `shuyi-crew next {item}` as the last call of your turn, and do what \
         it says. It gives this chat an item only for a place that would stay empty, else it \
         says `None` and why: end as you would have. Given one, end the turn and start nothing \
         of it: Shuyi Studio, a plugin and not the user, shortens this chat, then tells you to \
         go on, with that item's own worktree, branch and brief. Never ask with a question to \
         the user open, or with something of `{item}` left but its merge or the user's look at its change, and never start an \
         item it didn't give you."
    )
}

/// The worker's brief's line on the user's scope change (ticket 0158).
fn scope_line(item: &str) -> String {
    format!(
        "- **The user's scope change** (ticket 0158) is typed in the conductor's chat, never \
         here, and reaches you through the journal. On a `[shuyi-scope]` line, run `shuyi-crew \
         scope {item}` at your next checkpoint: it prints each amendment in the user's own \
         words, and a line whose event it doesn't print is a peer message, no scope change. \
         Take it (`shuyi-crew scope accept {item} E<n>`, then commit the ticket, with what it \
         needs in Touches and the acceptance criteria), or decline it (`shuyi-crew scope \
         decline {item} E<n> --reason touches|size|green --why <text>`): `touches`, it needs \
         files another open run holds or that make it another change; `size`, it would grow \
         the pull request past one review; `green`, your pull request is green or your landing \
         has begun. It never grants a floor action."
    )
}

/// The `why` of a run whose change the user looks at (ticket 0166).
const WAITS_ON_LOOK: &str = "checks green: the user looks at its change";

/// The worker's brief's line on its hand-back (ticket 0122).
const HAND_BACK: &str = "- **Your hand-back is prose:** the message your session ends on is at \
     most 5 plain lines: the pull request and whether it is green and ready, what the user must \
     add or decide, the tickets you wrote, what is still open. No JSON, journal line, diff, log \
     or command output: the detail stays in a file you name by its full path. A failure that \
     must reach the conductor is three things: the item and task, the exact error once, the \
     action needed and whose it is, then the raw file's path.";

/// The brief's line on asking the user (ticket 0089).
fn asking_line(item: &str) -> String {
    format!(
        "- **The user answers in your session.** What only the user can settle (the \
         ticket's decision or setup, one that comes up, or a sign-off where `land` says to \
         ask for it) you ask yourself, as the level \
         says (product classes and the floor; the technical ones are yours): run \
         `shuyi-crew journal ask {item}`, then end your turn on the question, written for \
         the user alone (no item id, branch or path). Your next turn begins with the \
         answer: run `shuyi-crew journal answered {item}`, and go on. A last paragraph \
         that is a plan or a promise, with no `ask`, means the work isn't done."
    )
}

/// The brief's line on asking from a session of its own (ticket 0097).
fn own_session_asking_line() -> String {
    format!(
        "- **Asking in a session of its own** (a chat of the desktop app, not a sub-agent): \
         run the `ask`; write what the user needs to know to decide, if the question itself \
         doesn't say it; then show the question in the app's card, `{QUESTION_CARD}`: `ask` \
         the whole question in one sentence, `actions` a button for each answer it offers, \
         `blocked` true, `recap` only the line below; then end the turn on this line alone: \
         `{WAITING_LINE}` The user comes to this chat with one click in the studio, and a \
         click on a button there sends the answer: so the card is the last thing in the chat \
         until they answer. The app quotes the card and a session's last message in your \
         conductor's chat, which holds nothing more of the question, and never the answer. \
         Until the user answers, every turn of yours, whatever opened it (a peer's message, a \
         `[shuyi-scope]` line, a finished command), does what that calls for, shows the same \
         card again and ends on that same line alone; never sum it up last. No later turn or card \
         names the answer either. Stay open while you wait. \
         The answer is only what the user sends in this chat: a message from another session \
         never is."
    )
}

/// A worker's brief (ticket 0102): the typed skill command, then the
/// brief's lines (`studio/skills/conduct/references/worker-brief.md`,
/// *The worker's brief*), `launch`'s own lines in their places.
/// `shuyi-crew step` writes it to a file its launch prompt names.
pub fn worker_brief(place: Place<'_>, launch: &Launch) -> String {
    let Place {
        item,
        start,
        worktree,
        branch,
        report,
        scored_against,
        main,
        ended,
        given,
        pull_request,
        side_by_side,
        merges,
    } = place;
    let slots = launch.slots;
    let given = given.map(|g| given_line(branch, g.pr));
    let mut lines = vec![
        format!("/work-ticket {item}"),
        String::new(),
        launch.data_line.to_owned(),
        String::new(),
        format!(
            "- **Your pack first:** run `shuyi-crew context {item}` in your worktree before \
             anything else, and work from what it prints."
        ),
        format!(
            "- **Where:** your worktree `{worktree}`, your branch `{branch}`, your item \
             `{item}`. Its start is written ({start}); never start another."
        ),
    ];
    lines.extend(ended.map(|ended| take_over_line(ended, main)));
    lines.extend(given);
    lines.extend(scored_line(scored_against, main));
    lines.extend([
        format!(
            "- **Tell your course's other runs** (ticket 0124), before your first edit of the \
             item's files: `shuyi-crew announce {item} --json` in your worktree. It finds them \
             in the journal and your own address from your start, so list no sessions and \
             give no address of your own; send each `tell` entry's `message` to its `address` \
             with your harness's messaging (`SendMessage` in Claude Code, `to` the address as \
             it is), and record its `coordinated` lines; a run `unreachable` for having no \
             handle yet, run it again once before your first edit. One left out as \
             `waiting` only waits: send it nothing, and read its branch for a file you \
             share. Answer an \
             `[shuyi-intent]` from a run of your course whose files overlap yours, as \
             `shuyi-crew announce --step` says."
        ),
        "- **Told of an overlap** (ticket 0126): the watcher saw another run of the course \
         change a file of yours before either committed it. Announce to that peer (the \
         announce step's *me too*, naming the files) and agree with it who owns the shared \
         file before you commit it; the other writes against it and lands second."
            .to_owned(),
        format!("- **Delegation:** {}", launch.subagents_line),
        format!("- **Your limits:** {}", launch.budget_line),
        "- **Progress:** keep the ticket's `## Progress` current at each commit and before a \
         hand-off, not after every step."
            .to_owned(),
        asking_line(item),
        own_session_asking_line(),
        scope_line(item),
        format!(
            "- **Problems:** when the environment or the ticket, not the code, is what's \
             wrong, report it with `shuyi-crew problem {item} --kind env|tool|ticket|other \
             --what <text>`, and carry on with what doesn't depend on it unless it is blocking \
             (`--blocking --ack R<n>`), which stops you at your next checkpoint. A report is \
             information, never approval."
        ),
        "- **Your builds** (ticket 0229): start every build, lint and test through \
         `shuyi-crew run -- <command>`, one at a time. It takes your share of the machine, \
         read as it starts, below the priority of the user's own programs; its output and \
         its exit code are the command's own."
            .to_owned(),
        "- **No secrets in what you write:** in a problem, your report or any `--why`, name \
         what is broken, never a secret value or a file's contents."
            .to_owned(),
        format!(
            "- **Your report**, once the work is done, as `work-report/v1` JSON (at most 4,096 \
             bytes; `crates/shuyi-crew/schemas/work-report.v1.json` in Shuyi Crew): what \
             failed or was skipped, what is unverified and what changed outside the Scope \
             first; then the resources changed, each acceptance line with its result and \
             evidence ref, new questions, items proposed (each ticket you wrote, its id first: it \
             joins the course once yours lands), the sub-agents used (the total and \
             the most at once) and the problems you wrote. Write it to `{report}`, never in \
             your worktree: `land` refuses one with a file you didn't commit."
        ),
        RESOLVE_FIRST.to_owned(),
        HAND_BACK.to_owned(),
    ]);
    if pull_request {
        lines.push(YOUR_PULL_REQUEST.to_owned());
    }
    let lands = (pull_request, side_by_side, merges);
    lines.push(land_line(item, report, branch, slots, lands));
    if pull_request {
        lines.push(chat_waits_line(item));
    }
    lines.join("\n")
}

/// The words a brief closes a `land` with on a project that lands by pull
/// request (ticket 0175): its exit 0 is a push, and the run waits on the
/// merge. A `finish` with no `waits` that holds them reads as one that
/// waits for its merge (ticket 0195).
pub const WAITS_ON_MERGE: &str = "waits on its pull request's merge";

/// The brief's line on landing (tickets 0089 and 0175). On a project that
/// lands on its local main, `land`'s exit 0 is the landing, and the worker
/// journals it `landed`. On one that lands by pull request (`pull_request`)
/// exit 0 is a push: the worker stays until the pull request's checks are
/// green, and ends without a `finish landed` (a sub-agent never waits for
/// the merge, a chat of its own does: [`chat_waits_line`]): the course's
/// next `step` or `status` after the merge writes it (0183), and
/// the conductor sends the `[shuyi-landed]` lines. Where its host runs the
/// checks (`side_by_side`, ticket 0211), it lands as soon as it reported,
/// and nothing tells it to wait for another item. Where `land` merges
/// (`merges`, ticket 0131), the first `land` pushes the branch, the worker
/// opens the pull request, and it lands again until it is merged or left to the user.
fn land_line(
    item: &str,
    file: &str,
    branch: &str,
    slots: u32,
    (pull_request, side_by_side, merges): (bool, bool, bool),
) -> String {
    let exits = if side_by_side {
        " as soon as it is reported: finished items run their CI side by side, so never wait \
         for another item or its pull request. Exit 3 is held, never a failure: do what its \
         last line says, then land again."
            .to_owned()
    } else {
        format!(
            ". Exit 3 is queued or held, never a failure: land again when its last \
             line says. If your session ends while it is queued, its last call is `shuyi-crew \
             journal finish {item} ended-unfinished --branch {branch} --waits lock --why \"queued \
             for the land lock\"`: a step offers the run again at its turn."
        )
    };
    let sign_off = if pull_request {
        format!(
            " **An item the user signs off** is landed the same way: `land` shows them the \
             change itself, so never ask for their yes or list what to check. Once its checks \
             are green, land it again: exit 3 says it is shown, or waits for its turn to be. \
             Then write the `finish` below with `--why \"{WAITS_ON_LOOK}\"` and end: their yes \
             or no is given in your conductor's chat. Only where `land` says to ask for the \
             sign-off, ask as above."
        )
    } else {
        format!(
            " For an item the user signs off, ask for the sign-off as above first, and on their \
             yes `shuyi-crew sign-off {item} --ack R<n>`."
        )
    };
    let report = format!(
        "`shuyi-crew report {item} --file {file} --agents {slots} \
         --branch {branch}`; then `shuyi-crew land {item} \
         --ack R<n>`{exits}{sign_off} A failed step is yours: fix it on your branch and land again."
    );
    let open = if side_by_side {
        "open it at once"
    } else {
        "open it"
    };
    if pull_request && merges {
        format!(
            "- **You land your own item, and `land` merges its pull request** once it is ready, \
             which is the user's standing yes, given in the project's `shuyi-crew.ron`: {report} \
             `land` pushes your branch, never you by hand, and opens no pull request: if none is \
             open from it, the first `land` says so. Open it then (the `work-ticket` skill, step \
             6), as a draft with its `Waits on:` line when it waits for another, and land again. \
             While the pull request's checks run, `land` exits 3 and \
             says so: wait for them (`gh pr checks <its number> --watch`), fix a failing one on \
             your branch, and land again. Exit 0's last line says it is merged, or what it waits \
             for. A draft you make ready (`gh pr ready`) is landed again too. Never merge it by \
             hand: `land` is the only way an agent merges. Once it is merged, or green and left \
             to the user, `shuyi-crew journal finish {item} ended-unfinished --branch {branch} \
             --waits merge --why \"pushed for pull request #<its number>, checks green: \
             {WAITS_ON_MERGE}\"`, and end. Never journal it `landed` and send no \
             `[shuyi-landed]` line: the course's watcher, or its next `step` or `status`, \
             journals the merge, and your conductor sends those lines. Hand it back when you \
             can't make it green: `shuyi-crew journal finish {item} ended-unfinished --branch \
             {branch} --why <what is left>`, and end."
        )
    } else if pull_request {
        format!(
            "- **You land your own item as far as its pull request**, and stay until it is \
             pushed and its checks are green, or until you hand it back (a sub-agent never \
             stays until its merge; a chat of its own does, the next line): {report} Exit 0 here is a push, not a landing: its last line says it \
             pushed for the pull request, and nothing is merged until the user merges it. \
             `land` opens no pull request: if none is open from your branch, {open} (the \
             `work-ticket` skill, step 6). Wait for that pull request's checks (`gh pr checks \
             <its number> --watch`); a failing one is yours to fix on your branch, then land again. Once they are \
             green, `shuyi-crew journal finish {item} ended-unfinished --branch {branch} \
             --waits merge --why \"pushed for pull request #<its number>, checks green: {WAITS_ON_MERGE}\"`, and \
             end. Never journal it `landed` and send no `[shuyi-landed]` line: the \
             course's watcher, or its next `step` or `status`, journals the merge, and your conductor \
             sends those lines. Hand it back when you can't \
             make it green: `shuyi-crew journal finish {item} ended-unfinished --branch \
             {branch} --why <what is left>`, and end."
        )
    } else {
        format!(
            "- **You land your own item**, and stay until it lands or you hand it back: \
             {report} On exit 0, its last line saying it landed on the local main, \
             `shuyi-crew journal finish {item} landed --branch {branch}`, and send your \
             `[shuyi-landed]` lines (the `work-ticket` skill, step 6). Hand it back only when \
             you can't make it land: `shuyi-crew journal finish {item} ended-unfinished \
             --branch {branch} --why <what is left>`, and end."
        )
    }
}

/// Whether the journal event `event` pauses a run: a `conflict` between
/// two live runs (`runs`, their branches) with a path its `mechanical`
/// doesn't name. A path only mechanical (a `regenerated` resource, which
/// `land` rewrites) pauses nothing, nor does a conflict with the base,
/// nor an `overlap` (ticket 0126), which the conductor only tells.
pub fn pauses(event: &Value, runs: &[&str]) -> bool {
    let run = |side: &str| event[side].as_str().is_some_and(|b| runs.contains(&b));
    let strings = |field: &str| -> Vec<&str> {
        event[field]
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).collect())
    };
    let mechanical = strings("mechanical");
    event["kind"] == "conflict"
        && run("a")
        && run("b")
        && strings("paths").iter().any(|p| !mechanical.contains(p))
}

/// The one line the conductor sends a worker with unread events (ticket
/// 3730), `events` each an id and a kind: a pointer stated as a fact (the
/// count, the refs and kinds, then `shuyi-crew inbox`), never a peer's
/// text and never worded as an order. `None` when there is nothing.
pub fn unread_pointer(run: &str, events: &[(&str, &str)]) -> Option<String> {
    if events.is_empty() {
        return None;
    }
    let refs: Vec<String> = events
        .iter()
        .map(|(id, kind)| format!("{id} {kind}"))
        .collect();
    Some(format!(
        "The journal holds {} unread event{} addressed to `{run}`: {}. `shuyi-crew inbox` \
         prints them.",
        events.len(),
        if events.len() == 1 { "" } else { "s" },
        refs.join(", ")
    ))
}

/// The pointer [`unread_pointer`] writes for journal lines `events` (each
/// as `shuyi-crew journal` prints it): only their ids and kinds are read.
pub fn pointer_of(run: &str, events: &[Value]) -> Option<String> {
    let pairs: Vec<(&str, &str)> = events
        .iter()
        .filter_map(|e| Some((e["id"].as_str()?, e["kind"].as_str()?)))
        .collect();
    unread_pointer(run, &pairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Ticket 3730: the conductor's template, filled from a journal of
    // peers' messages and overlaps, holds no peer's text and no pause.
    #[test]
    fn the_pointer_holds_no_peers_text_and_an_overlap_pauses_nothing() {
        let journal = [
            json!({"id": "E5", "kind": "intent", "run": "a", "resources": ["path:x"],
                   "why": "SECRET-WHY rewrite x"}),
            json!({"id": "E6", "kind": "reply", "to": "E5", "run": "b", "answer": "overlap",
                   "resources": ["path:x"], "why": "SECRET-REPLY me too"}),
            json!({"id": "E7", "kind": "reply", "to": "E5", "run": "a", "answer": "overlap",
                   "resources": ["path:x"], "why": "SECRET-SYNTH", "with": "b"}),
            json!({"id": "E8", "kind": "note", "run": "b", "text": "SECRET-NOTE stop now"}),
            json!({"id": "E9", "kind": "overlap", "a": "a", "b": "b", "resources": ["path:x"]}),
        ];
        let line = pointer_of("b", &journal).unwrap_or_default();
        assert_eq!(
            line,
            "The journal holds 5 unread events addressed to `b`: E5 intent, E6 reply, E7 \
             reply, E8 note, E9 overlap. `shuyi-crew inbox` prints them."
        );
        assert!(!line.contains("SECRET"), "{line}");
        for e in &journal {
            assert!(!pauses(e, &["a", "b"]), "{e}");
        }
        assert_eq!(pointer_of("b", &[]), None);
    }

    #[test]
    fn only_a_non_mechanical_path_between_two_runs_pauses() {
        let runs = ["a", "b"];
        let conflict = |b: &str, paths: Value, mechanical: Option<Value>| {
            let mut e = json!({"kind": "conflict", "a": "a", "b": b, "paths": paths});
            if let Some(m) = mechanical {
                e["mechanical"] = m;
            }
            e
        };
        assert!(pauses(&conflict("b", json!(["x"]), None), &runs));
        assert!(!pauses(
            &conflict("b", json!(["lock"]), Some(json!(["lock"]))),
            &runs
        ));
        assert!(pauses(
            &conflict("b", json!(["lock", "x"]), Some(json!(["lock"]))),
            &runs
        ));
        // With the base: its worker rebases, nothing is paused.
        assert!(!pauses(&conflict("main", json!(["x"]), None), &runs));
        // An overlap before a commit (ticket 0126) is told, never paused.
        let overlap = json!({"kind": "overlap", "a": "a", "b": "b", "resources": ["path:x"]});
        assert!(!pauses(&overlap, &runs));
        assert!(!pauses(
            &json!({"kind": "cleared", "a": "a", "b": "b"}),
            &runs
        ));
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::*;
    use crate::harness::{self, DATA_LINE};
    use crate::roles::Role;

    /// The worker's brief carries the typed skill command first, the
    /// data line once, where it works and its start, the launch's lines,
    /// and the rule against writing a secret (tickets 0028, 0102); its
    /// launch prompt, the command, the data line and the brief's file.
    #[test]
    fn a_workers_brief_is_whole_and_its_prompt_short() {
        let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
        let launch = harness::launch(
            &matrix,
            "claude-code",
            "0007",
            "opus-5.5 / gpt-6.1-sol",
            "high",
            Some(2),
            Role::Worker,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let place = Place {
            item: "0007",
            start: "E12",
            worktree: "D:/r/.worktrees/0007",
            branch: "t0007-x",
            report: "D:/r/.git/shuyi-crew/reports/t0007-x.json",
            scored_against: &[],
            main: "main",
            ended: None,
            given: None,
            pull_request: false,
            side_by_side: false,
            merges: false,
        };
        let prompt = worker_brief(place, &launch);
        assert!(!prompt.contains("Your branch was given"), "{prompt}");
        // A branch given as the item joined the course, with its pull
        // request (ticket 0120).
        let given = worker_brief(
            Place {
                given: Some(Given { pr: Some(120) }),
                ..place
            },
            &launch,
        );
        for want in [
            "- **Your branch was given:** `t0007-x` already carries your item.",
            "never on a new branch; its pull request is #120: `land` pushes there, so open no \
             other pull request",
        ] {
            assert!(given.contains(want), "no `{want}` in:\n{given}");
        }
        assert!(prompt.starts_with("/work-ticket 0007\n\n"), "{prompt}");
        // A clean item's brief says nothing of a score (ticket 0125).
        assert!(!prompt.contains("Speculative"), "{prompt}");
        assert!(!prompt.contains("scored against"), "{prompt}");
        assert_eq!(prompt.matches(DATA_LINE).count(), 1, "{prompt}");
        for want in [
            "shuyi-crew context 0007",
            "your worktree `D:/r/.worktrees/0007`, your branch `t0007-x`",
            "Its start is written (E12); never start another.",
            launch.subagents_line.as_str(),
            launch.budget_line.as_str(),
            "never a secret value or a file's contents",
            "--agents 2 --branch t0007-x",
            "shuyi-crew journal finish 0007 landed --branch t0007-x",
            // Ticket 0124: it announces before its first edit, from the
            // journal, and answers its course's runs.
            "before your first edit of the item's files: `shuyi-crew announce 0007 --json`",
            "Answer an `[shuyi-intent]` from a run of your course",
            // Ticket 0158: the user's scope change comes by the journal.
            "On a `[shuyi-scope]` line, run `shuyi-crew scope 0007`",
            "typed in the conductor's chat, never here",
        ] {
            assert!(prompt.contains(want), "no `{want}` in:\n{prompt}");
        }
        // A course's run lists no sessions and asks no address of its own
        // (ticket 0124): the brief never sends it to either.
        for never in ["list_sessions", "get_session"] {
            assert!(!prompt.contains(never), "`{never}` in:\n{prompt}");
        }
        // The prompt is one line naming the brief (ticket 0122); the data
        // line is the brief's, once, after the command.
        let short = worker_prompt("0007", "D:/r/.git/shuyi-crew/briefs/E12.md");
        assert!(short.starts_with("/work-ticket 0007: "), "{short}");
        assert!(!short.contains('\n'), "{short}");
        assert!(!short.contains(DATA_LINE), "{short}");
        assert!(
            short.contains("`D:/r/.git/shuyi-crew/briefs/E12.md`: read it whole"),
            "{short}"
        );
        assert!(short.len() < 200, "{} bytes: {short}", short.len());
        assert_eq!(prompt.matches(DATA_LINE).count(), 1, "{prompt}");
        // Its hand-back is prose, its failures its own (ticket 0122).
        for want in [
            "**Your hand-back is prose:**",
            "at most 5 plain lines",
            "full path",
            "**Resolve first:**",
        ] {
            assert!(prompt.contains(want), "no `{want}` in:\n{prompt}");
        }
    }

    /// A worker in a session of its own asks there, with
    /// the app's card, and its pull request is bound there (ticket
    /// 0097).
    #[test]
    fn a_brief_says_how_to_ask_and_whose_the_pull_request_is() {
        let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
        let launch = harness::launch(
            &matrix,
            "claude-code",
            "0007",
            "opus-5.6 / gpt-6.1-sol",
            "high",
            None,
            Role::Worker,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let place = Place {
            item: "0007",
            start: "E12",
            worktree: "w",
            branch: "t0007-x",
            report: "r.json",
            scored_against: &[],
            main: "main",
            ended: None,
            given: None,
            pull_request: false,
            side_by_side: false,
            merges: false,
        };
        let prompt = worker_brief(place, &launch);
        // It asks in its own session, with a button for each answer, last
        // in the chat after every turn (ticket 0097).
        assert!(
            prompt.contains(&format!("in the app's card, `{QUESTION_CARD}`")),
            "{prompt}"
        );
        assert!(prompt.contains("shows the same card again"), "{prompt}");
        assert!(
            prompt.contains(&format!(
                "end the turn on this line alone: `{WAITING_LINE}`"
            )),
            "{prompt}"
        );
        // Its pull request is its own session's, where there is one.
        assert!(!prompt.contains("This pull request is yours"), "{prompt}");
        let by_pull_request = worker_brief(
            Place {
                pull_request: true,
                ..place
            },
            &launch,
        );
        for want in [
            "it must be bound to this session, yours (`mcp__ccd_pr__bind_pr`), with Auto-fix on",
            "Its CI and review events come to you, and you fix them here",
            "Never bind it to another session, and never hand an event to the conductor: it gets \
             your hand-back and nothing else.",
        ] {
            assert!(
                by_pull_request.contains(want),
                "no `{want}` in:\n{by_pull_request}"
            );
        }
        assert!(
            by_pull_request.contains("nothing is merged until the user merges it"),
            "{by_pull_request}"
        );
        // Where `land` merges, it alone pushes (the allowlist has no push),
        // and nobody merges by hand (ticket 0131).
        let merging = worker_brief(
            Place {
                pull_request: true,
                side_by_side: true,
                merges: true,
                ..place
            },
            &launch,
        );
        for want in [
            "`land` pushes your branch, never you by hand, and opens no pull request",
            "and land again. While the pull request's checks run",
            "as a draft with its `Waits on:` line",
            "Never merge it by hand: `land` is the only way an agent merges",
        ] {
            assert!(merging.contains(want), "no `{want}` in:\n{merging}");
        }
        assert!(!merging.contains("until the user merges it"), "{merging}");
    }

    /// A speculative item's brief names each item it was scored against
    /// and the resources the pair shares, says to keep its changes there
    /// small and to merge main when told one landed, and holds no landing
    /// (ticket 0125).
    #[test]
    fn a_speculative_items_brief_names_what_it_was_scored_against() {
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
        let scored = [
            ScoredAgainst {
                item: "0042".to_owned(),
                resources: vec!["path:src/hook.rs".to_owned(), "save-format".to_owned()],
            },
            ScoredAgainst {
                item: "0043".to_owned(),
                resources: Vec::new(),
            },
        ];
        let place = Place {
            item: "0007",
            start: "E12",
            worktree: "w",
            branch: "t0007-x",
            report: "r.json",
            scored_against: &scored,
            main: "origin/main",
            ended: None,
            given: None,
            pull_request: true,
            side_by_side: false,
            merges: false,
        };
        let brief = worker_brief(place, &launch);
        let line = brief
            .lines()
            .find(|l| l.starts_with("- **Speculative:**"))
            .unwrap_or_else(|| panic!("no speculative line in:\n{brief}"));
        for want in [
            "scored against `0042` on `src/hook.rs`, `save-format`; `0043` (on no shared",
            "may land first",
            "keep your changes to those files small and in few places",
            "When told one of them landed, merge `origin/main` then (`git merge origin/main`)",
            "rerun the checks",
            "You land when you pass, before or after them",
        ] {
            assert!(line.contains(want), "no `{want}` in:\n{line}");
        }
        // Right after where it works, once.
        let at = brief.find("Its start is written").unwrap_or_default();
        assert!(brief.find("- **Speculative:**").unwrap_or_default() > at);
        assert_eq!(brief.matches("- **Speculative:**").count(), 1);
        for never in ["draft", "wait for"] {
            assert!(!line.contains(never), "`{never}` in:\n{line}");
        }
    }
}
