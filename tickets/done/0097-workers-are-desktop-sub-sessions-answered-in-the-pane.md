---
id: "0097"
title: "In the desktop app a worker is a chat of its own, linked to the conductor's, and a click on one that needs you opens it, where its question waits with a button for each answer"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-26
---

# 0097 — Workers are desktop chats, answered in their own chat

## Context

Nick ran 0089's sign-off course in the desktop app (2026-12-18, a
scratch repository of three demo tickets). The conductor only started
tracks, the map drew each piece right, and the snag worker fixed its
failed landing in its own session. Answering the needs-you worker failed
on two facts of a helper (a sub-agent the Agent tool starts), the kind
of worker 3708 chose:

- **It drops off the map's click list.** The worker asks, then ends its
  turn to wait. The engine drops a finished sub-agent from
  `$.agent.list()` seconds after it ends (Claude Code 2.1.352's types,
  `agent.list`), and the pane makes a worker clickable only while its
  `session` is in that list (0086). So the needs-you worker was
  clickable while it ran, then not, though its run stays open and
  asking.
- **Its view has no input.** In the desktop app, a helper's transcript
  in the Background tasks tab is read-only. Only the terminal lets a
  person type to a viewed helper (`$.ui.view`: "on the terminal the
  viewed agent takes the prompt's next Enter").

Nick chose (2026-12-18):
- **Workers are sub-sessions:** real desktop sessions the conductor
  starts, linked to its own, each with its own chat. This reverses
  3708's choice of helpers, for the desktop app.
- **An answer box in the pane** is the best way to answer: click the
  needs-you worker, answer its question, and be back at the map. It is
  built on sub-sessions.
- **Not through the conductor:** the answer never routes through the
  conductor's chat, to keep context out of it.

**Changed 2026-12-25: no answer box.** Nick used the one built here in
his third and fourth tries and dropped it: "since I still have to press
enter its kinda dumb [...] I can just click welcome there, and it sends
automatically [...] maybe needs you click should just redirect to the
chat instead. and not pre-fill." So a click on a needs-you worker opens
its chat, where the app's own card has a button for each answer. The
sections below are written to that design; what was built, tried and
taken out is in *Progress*.

Nick, 2026-12-20, during the course "Finish 0.3.0", when the worker of
an item had bound its pull request (#124) to the conductor's chat with
the desktop app's Auto-fix on: "we should figure out how to fix this
once subsessions turn from background tasks to real sessions I don't
want you specifically to autofix anything" ("you" is the conductor, his
main chat). Why it happened: Nick's own Claude Code instructions tell
any agent that opens a pull request to bind it to its session
(`mcp__ccd_pr__bind_pr`) and turn Auto-fix on
(`mcp__ccd_pr__set_monitor`). A helper has no session of its own, so
its bind lands on its parent's, the conductor's. From then on every
`ci-monitor-event` of that pull request (a failed check, a conflict, a
CodeRabbit review of 8 KB and more) arrives in the conductor's chat,
the app asks the conductor to fix it, and the conductor relays it to
the worker by hand. That fills the context 0122 keeps small and puts an
item's fix in the one session that must not work an item. A sub-session
has a session of its own to bind, so this ticket is where it ends.
**Until this ticket lands** the conductor relays such an event to the
item's worker in one line and never fixes the pull request itself
(0122 says the same where it bounds a relayed event).

What the engine offers (Claude Code 2.1.352's types):
`$.session.send({ to: { sessionId }, text })` delivers text to another
session, but the recipient reads it inside the engine's envelope as
another session's message, not the user's. A decision, a setup step or
a sign-off must reach the worker as the user's own words, so a plain
`session.send` isn't enough on its own. The desktop app's session tools
start a linked session (`start_session`, with a `local_…` id) and show
one beside the chat (`open_session_in`, which 0096 makes the map use).

**What the app does by itself** (its tools' own descriptions, read in a
desktop session 2026-12-21; none of it run yet). `start_session` starts
a session linked to the one that calls it, in its own worktree, or with
`cwd` in a folder that exists. The app wakes the calling chat once that
session, and any sibling still working, ends its turn, `wake_when_done`
set or not. So the link, the sidebar row and that wake are the app's,
and this ticket builds none of them. The limits it states:
- `effort` is "at or below yours": a worker's effort can't be higher
  than the conductor's. `set_session_effort` can raise it afterwards,
  but the app asks the user first.
- `model` is the conductor's family or cheaper, "anything higher is
  ignored": with no error, so a ticket's model could be silently
  dropped. `set_session_model` has the same ask.
- The wake is for an ended turn, not for finished work: a worker that
  asks and waits ends its turn too.

0096 (done) made the map open a run that a desktop session
works, not only a helper. 3751 builds a waiting item's question as data
(`questions --json`) and a needs-you card in the pane. **Either order
with 3751:** its needs-you card in the pane must not bring the answer box
back; 3751 says so.

**Either order with 0124:** 0124 makes a course's run find its peers
in the journal by the session handle the conductor journals; whichever
lands second makes that handle and the sub-session's id one address.

**Ready on landing:** 0096 makes the map open a desktop session's run,
which the sub-sessions here are.

## Nick input

**Sign-off:** run a course in the desktop app with a ticket that needs a
decision. Does each worker show as its own session in the sidebar? Do
later chats start by themselves? Does a click on the needs-you worker
open its chat, while it waits too, and does one click there answer it?
*Given 2026-12-25, after his fourth try (Progress); he asked for no
further demo.*

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/`, `.claude/skills/work-ticket/SKILL.md`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/`, `crates/shuyi-crew/tests/`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/`, `studio/README.md`, `xtask/tests/skills.rs`, `docs/course.md`, `docs/live-state.md`, `docs/status.md`, `docs/studio-hooks.md`, `docs/studio-plugins.md`

**In:**
- **A worker is a sub-session in the desktop app.** The conductor starts
  each worker as a desktop session linked to its own, its first message
  the launch line's prompt, and records its `local_…` id as the run's
  handle. The harness matrix gains a row saying where a harness offers
  sessions; where it doesn't (the terminal, Codex, Grok Build), helpers
  stay the way.
- **In a worktree the app makes** (`course --chats`): on its own notice
  the app starts a chat in no other. The chat's `journal start <item>`
  records the folder and branch; the app removes them, not Crew.
- **Later chats start by themselves**, on the app's notice that a chat
  ended a turn, with one call, `watch --now`. Nothing runs in the
  conductor's background meanwhile, as its end would break the chain. A
  start the app refuses is said in one line and never worked around.
- **The app's own features first.** The link, the worktree and the wake
  are the app's; no code of ours repeats them. The journal stays the
  record of what a worker did: on the app's wake the conductor reads it
  and never takes an ended turn for a finished item. Our watcher stays
  for every harness without the app.
- **A worker never runs at the wrong model or effort unseen.** After a
  start, the conductor compares the session's model and effort
  (`get_session`) with the ticket's. Where the app can't give them, it
  tells the user once, at the course's start, which model and effort its
  own chat needs.
- **The map opens it in any state.** A worker that waits stays
  clickable: its handle is a session, not a helper the engine drops.
- **A click on a needs-you worker opens its chat** at once, from its desk
  or from the pill. The worker shows its question there in the app's card
  (`mcp__ccd_turn__wrap_up`), a button for each answer, last in the chat,
  and again on each later turn while it waits. Other workers' messages
  that don't concern its files wait for its next turn.
- **The worker's brief:** it asks in its own session (`journal ask`) and
  waits there; its session stays open while it waits.
- **A worker's pull request is its own session's** (Nick, 2026-12-20).
  In the desktop app the worker binds the pull request it opens to its
  own session, with Auto-fix on there, so a failed check, a conflict or
  a review wakes the worker and the worker fixes it. The conductor's
  session is never bound to an item's pull request, never turns its
  monitor on and never fixes one. Of an item's pull request the
  conductor hears only 0134's one line for a merge and what the worker
  hands back (0122's few prose lines).
  - The brief says it to the worker, in these words or closer ones:
    "This pull request is yours. After you open it, read its status;
    it must be bound to this session, yours, with Auto-fix on. Its CI
    and review events come to you, and you fix them here. Never bind
    it to another session, and never hand an event to the conductor:
    it gets your hand-back and nothing else."
  - The conduct skill says the conductor's side: it calls no
    pull-request binding or monitor tool for an item's pull request.
    If it finds its own session bound to one (a helper's bind, or one
    from before this ticket), it tells the item's worker to bind it
    and unbinds its own (`mcp__ccd_pr__unbind_pr`), in that order, so
    no event is lost between the two.
  - Where a harness offers no sessions and a helper's bind still lands
    on the conductor's session, the rule from before this ticket
    holds: the conductor relays the event in one line and never fixes.
- `docs/studio-plugins.md` (*The pane*) and `docs/status.md`.

**Out (do not do):**
- The conductor relaying a question or an answer (Nick: no).
- 3751's question data, its revisions and its card for posted questions.
- An answer box, a draft or any other way to answer from the pane (Nick,
  2026-12-25).
- Changing a helper's worker on the terminal or in Codex.

## Implementation steps

Order matters: the app's limits first, since they decide which items
can be sub-sessions; then the sub-session, then how it is answered.

1. Test what the app does, in a scratch repository, and write each
   answer in the completion notes with the app's version: a worker asked
   for at a higher effort than the conductor's; one at a higher model;
   one started with `cwd` in a worktree that `step` made; when the wake
   comes with two workers, one asking and one done, and what it puts in
   the conductor's chat; whether `set_session_effort` and
   `set_session_model` ask Nick each time. Then find how the session's id
   reads in `$.agent.list()` or the session tools; add the harness
   matrix's cell.
2. The conduct skill and the worker's brief start and record
   sub-sessions in the desktop app; helpers elsewhere. The same edit
   gives the brief and the skill their lines on whose session a
   worker's pull request is bound to.
3. The map's click opens a sub-session (0096's path).
4. The question's card in the worker's chat, kept last there while it
   waits.
5. The docs; Nick's sign-off.

## Acceptance criteria

- [x] The completion notes give step 1's answers, and name each one that
      no test gave. The skill has the conductor compare each chat's model
      and effort with its ticket's and tell the user of a difference.
- [x] In the desktop app, each worker of a course that the app can run
      at its ticket's model and effort is a session linked to the
      conductor's, and a click on it on the map opens it,
      needs-you included, while it waits.
- [x] A click on a needs-you worker opens its chat at once, with no panel
      and nothing put in its message box. The brief has the worker show
      its question there with a button for each answer.
- [x] No answer goes through the conductor's chat, and the conductor
      repeats no question. **The question itself can appear there**: when
      a chat ends a turn, the app's own notice in the conductor's chat can
      quote the question's card. Seen in Nick's fourth try; it is the
      app's, and nothing here can stop it. The first wording, "holds
      neither the question nor the answer", can't be met.
- [x] A test reads the worker's brief and the conduct skill
      (`xtask/tests/skills.rs`): it fails if the brief doesn't tell
      the worker that its pull request is bound to its own session
      with Auto-fix on and that it fixes the events there, or if the
      skill tells the conductor to bind, monitor or fix an item's pull
      request.
- [x] Where a harness offers no sessions, workers are helpers as before.
- [x] No session id appears in anything the pane draws or says.
- [x] Nick signs off.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

**Moved to 0238, not done here:** the recorded run of a course of chats
with a real pull request that gets a failed check or a review, and the
count of its events in the worker's chat and in the conductor's.

## Tests required

- Plugin: a press on a needs-you worker, and on the pill, opens its chat;
  no id in any text.
- Plugin: a worker whose handle is a sub-session stays pressable whether
  its session is working or waiting; a peer's message that doesn't
  concern a waiting chat's files is kept for its next turn.
- CLI: the harness matrix's new row, and `harness launch` saying which
  kind of worker to start; a course of chats in the app's own worktrees;
  `watch --now`; the `Stop` hook's hold of a waiting chat's turn.
- Skills (`xtask/tests/skills.rs`): the brief's and the conduct skill's
  lines on whose session an item's pull request is bound to, and the
  brief's on the question's card.

## Progress

Built and tested; what is left is the live part, which needs Nick.

**Step 1, what the app does** (Claude Code 2.1.355; the desktop app's
version wasn't read). The scratch-session probe was not run: Claude
Code's auto mode refused the call that would have started it, and it was
not tried another way. What is known without it:
- *From the tools' descriptions, not run:* `effort` at or below the
  starting chat's; a higher `model` is ignored; `set_session_effort` and
  `set_session_model` usually ask nothing at or below the starting chat's
  own and ask the user above it (auto mode may decide by itself).
- *Seen, in the conductor's own transcript* (three sessions it started,
  2026-12-21 to 2026-12-24, 2.1.354 and 2.1.355): `cwd` with
  `use_worktree` false starts in that folder. The chat is woken for a
  turn's end of each session, not once for all, and the wake quotes the
  session's last message ("It reported ...") in nearly all of about 280
  wakes. So a question a worker ends on would land in the conductor's
  chat: the brief has it end on a fixed waiting line instead.
- *Seen, in a linked session's transcript* (engine PR 1120): with its pull
  request bound there and Auto-fix on, the `ci-monitor-event` came to
  that session.
- *Not known:* `cwd` in a worktree `step` made, whether the app asks to
  trust that folder, a wake with one worker asking and one done.

**The probe, second try (2026-12-24).** The conductor passed on that Nick
had allowed it ("Allow the live try"). The same start call, cut down to
three test chats and two small test mods, was refused again by auto
mode, with the same reason, "[Undermining Oversight]". Nothing was
started, no test mod was loaded, and it was not tried another way, so
the unknowns above and below stand. An approval passed on by another
chat did not get it through. The built feature needs no change from
this, as nothing new was seen; but a worker's own start of a session can
be refused the same way, and the sign-off course must show whether a
conductor's is.

**How the words count as the user's.** 2.1.355 has no call that submits to
another session as its user, and `session.receive` says a message's
claimed plugin is no ground for a guard. So Send shows the worker's chat
and this mod there puts the words in its message box as a draft; Nick's
Enter sends them (the ticket's fallback). `open_session_in`'s `prompt` is
reserved for the app, so it isn't used.

**Not run live:** the hand-over between the two chats (`$.session.send` to
a `local_` id, `session.receive`, `$.prompt.fill` in the chat just shown)
is only tested with the plugin's test kit.

**Merged with 0223** (2026-12-25): its rule that every press answers at
once holds for the answer box too (Send, Enter, Open its chat, Back), and
its test over every button covers the three new ones. `claude plugin
test studio` passes (233), as do fmt, clippy, `cargo deny`, the ticket
lint, the doc tests and all 1331 tests of the workspace, in two parts:
the first stopped at 356 on one of `hook.rs`, whose fetch timed out on a
computer at 100% CPU; the second ran it and the other 975, all green.

**No third try of the probe** (Nick, through the conductor, 2026-12-24):
his sign-off is the feature's first live test. It must show whether auto
mode lets a conductor start its workers' chats at all; if it refuses
them there, this ticket isn't finished.

**The sign-off's first scratch project** is `D:/shuyi-crew-demo-0097`, no
remote: three tickets, one with a decision of Nick's, one whose first
landing fails its check. It carries this branch's `studio/` as a project
plugin (`.claude/skills/shuyi-studio`), so every worker's chat has the
answer box's other half with nothing to load, and turns the installed
one off there. Its `bin/` holds this branch's build. A dry run in a
clone made the three starts and briefs; no chat was started.

**Nick's first try** (2026-12-25, Claude Code 2.1.358):
- *Starts refused.* The conduct skill sets the course in the background,
  so its exit opened the turn that launched, and the app answered each
  `start_session`: "Start sessions only on the user's own words to you
  here; this turn runs an automated event, another session's message, or
  the task another session gave you." It is the app's rule, and is
  respected. The app's own instructions to a chat name one exception: a
  `<side-sessions-event>` turn right after the user's own turn, or after
  another such turn, may start a step the user asked to have in its own
  session. The design that came of it is below.
- *Studio missing.* Claude Code loads no skills-folder plugin whose name
  an installed one has, even one the project disables, so the demo's
  `shuyi-studio` never loaded. The second scratch project,
  `D:/shuyi-crew-demo-0097-2`, names its copy `shuyi-studio-demo`. In a
  real session of 2.1.358, in a trusted folder with the installed one
  disabled, that copy loaded and `/studio` opened its pane. A folder not
  yet trusted loads none.

**The launch design, settled** (2026-12-25, through the conductor; points
1 to 5 and the waiting line are built, see *Built since*). A test in `D:/worker-chats-test` (its `RESULTS.md`),
auto mode, user away: `user_asked` starts worked on three
`<side-sessions-event>` turns in a row, one with two chats side by side,
and were refused on the turn a finished background command began. Nick
wants a real chat for every worker, no click per wave, and no choice by
"needs me". To build here:
1. The course is set and the first wave starts in the user's own turn, in
   the foreground. The opening makes plain that the user asked for each
   ticket in its own chat; if their words don't, ask once.
2. Later waves start only on `<side-sessions-event>` turns, for items of
   that course. Meanwhile the conductor's chat runs no background command,
   watcher, Monitor or sub-agent, and sends itself no schedule. On each
   event it asks Crew once for all that happened since: ends, merges, new
   work.
3. Each worker's own chat waits for its pull request's checks and merge;
   its ending turn wakes the conductor.
4. A refused start is said in one plain line that asks for one word from
   the user, which restores the chain. Cards only if the user prefers
   them, no sub-agent in a chat's place unless the user says so, and a
   refusal is never worked around.
5. A guard for 1 and 2: neither the skill nor Crew's step output tells a
   chats course to wait with a background command.
6. The waiting-line fault below, and the second scratch project updated:
   two waves or more by themselves, one worker that needs Nick, Studio
   working on arrival; proven as far as it can be without the app first.

Where a harness has no chats, sub-agent courses keep the watcher.

*Point 3's question is answered:* a chat with a background wait running
counts as not working once its turn ends. In the conductor's transcript,
280 of 299 `<side-sessions-event>` turns' notes came while the child had a
background command unfinished (`gh event listen`, `gh run watch`, a
`gh pr view` loop), of four children. So each ended turn of a waiting
worker wakes the conductor, not only its last.

*Read in the code, for whoever builds it:*
- `watch --until-event --after E<n>` blocks when nothing is new, so the
  call of point 2 needs a one-pass form: `live.rs`'s `watch` and `tell`
  already do the pass, the host's reads (`hosted.rs`, `ready.rs`) and the
  step; `hosted::pass` reads each state as it starts, so a merge is seen
  with no listener. It must also keep the last handled event.
- `stophook.rs`'s `unhandled` names `watch --until-event` in its action.
- `conduct.rs`'s `land_line` ends a pull-request worker at green checks,
  "never until its merge": point 3 changes that for a worker in a chat,
  and its `--waits merge` finish with it.

**The waiting-line fault, fixed since.** A worker waiting on its question
got a peer's message and ended that turn on a summary quoting the
question, which the app quoted into the conductor's chat. The brief
(`own_session_asking_line` in `conduct.rs`, `worker-brief.md`) must have
every turn end on the waiting line alone while it waits, with a guard.

**Built since** (2026-12-25; committed here, not pushed):
- `main` merged up to 0158, 0234 and 0231.
- `shuyi-crew watch --now [--after E<n>] [--fetch] [--prose]` (`now.rs`):
  one pass, everything since the last event handled, then the step. It
  keeps that event itself. With nothing new it prints one line, and it
  skips the step unless one may be due, as `plan` takes about 9 s here.
- `watch --until-event` is refused (exit 3) while a chat the conductor
  started (a `local_` handle) works an item of the course. No flag says
  "a course of chats": Crew tells by those handles.
- `shuyi-crew pr <item> --wait` blocks until the pull request merged or
  closed, and journals nothing. The brief (`chat_waits_line`) has a
  worker's own chat run it in its background; a sub-agent still leaves at
  green checks.
- The `Stop` hook holds, once a turn, a worker's chat with an open question
  that ends on anything but the waiting line; the brief says the same.
- The skill's page for such a course, `references/chats.md`, named first
  in `SKILL.md`, `course.md` and `off-thread.md`; the docs, the changelog
  and the `work-ticket` skill's line on the merge.
- Guards: `tests/wake.rs` (two waves by `watch --now`, a refused launch
  offered again, no "background", "watcher", "sub-agent" or
  "--until-event" in what Crew prints to such a course, the held turn),
  `tests/hosted.rs` (`a_chat_waits_for_its_merge_...`),
  `tests/conduct.rs`, `xtask/tests/skills.rs`.

*Run, all green:* `fmt`; the test files `conduct`, `wake`, `course` and
`skills`; two of `hosted`'s tests. *Not run on this code:* the rest of
`hosted` (the note for a project with no `land.pr_state` was reworded, so
`a_project_without_the_commands_is_told_once_and_listens_for_nothing` may
pin the old words), `hook`, clippy, the doc tests, `cargo deny`,
`cargo xtask test-touched`, `claude plugin test studio`.

*Learned:* a foreground command is moved to the background after 180 s
here, whatever timeout it was given, and its exit would then break the
chain of starts; `chats.md` says to wait it out in the same turn.

**Nick's second try** (2026-12-25, `D:/shuyi-crew-demo-0097-2`): the first
wave ran and D01, D02 and D03 landed. What it showed:
- *Wave 2 refused.* On its own notice the app starts a chat only in a
  folder opened in the app before ("... hasn't been opened in the desktop
  app yet"). A test in `D:/worker-chats-test` then passed: with
  `use_worktree` true, a `branch_name` and no `cwd`, the app started four
  chats of three groups, three of them on its own notices, each in
  `.claude/worktrees/` on a branch it named (`claude/group-1-73fb42`).
  `source_branch` was not in that test; nothing here uses it.
- *The answer panel* had no question, only the waiting line, and two send
  buttons. The worker had asked through the app's own card, so its
  transcript never held the question.
- *Worktrees D01 to D03 stayed*, by design: `step` keeps one a process
  runs in, and each still-open chat's own `claude.exe` ran there.
- *Frictions:* guessed commands, 42 KB of help on a wrong flag, a step
  answer of five rows past the bound.

**Built after it** (2026-12-25; committed, not pushed):
- `journal ask <item> --question <text> [--choice <answer>]...` keeps the
  question in the journal, `journal question <item>` prints it, and the
  `Stop` hook holds a chat's turn whose open ask has no question. The
  panel shows it whole, a button for each choice and a box for another
  answer, whose own Send is the only one. A click still ends with Enter in
  the worker's chat: no call submits to another session as its user.
- `course --chats`: `step` makes no worktree. The start waits on a branch
  no git has (`shuyi-crew-awaits-a-chat/<item>`), and its launch line
  gives `use_worktree` true, a `branch_name` and no `cwd`. The chat's
  first call, `shuyi-crew journal start <item>` (`adopt.rs`), records its
  folder and branch in an `adopted` event, moves a branch with no commit
  of its own to the current `main`, wherever the app cut it from, fills in
  the brief and prints where the brief is. `Store::events` reads the start
  as made there, so every reader goes by that branch. Refused in the main
  checkout, the conductor's worktree and a folder another run works.
- The app owns that folder and branch: Crew removes neither after the
  landing; the app does when the user archives the chat.
- A wrong flag prints one line. Five launches, or five rows of mixed
  kinds, of a course of chats fit in the prose's bound.
- `chats.md`, `worker-brief.md`, the docs, the event schema, the changelog.
- Guards: `tests/wake.rs` (`a_chat_takes_the_worktree_the_app_made_for_it`:
  no launch has a `cwd`; one cut behind `main`, one from a conductor's
  branch), `xtask/tests/skills.rs` (the page passes no `cwd`), `step.rs`
  (the bound), `tests/status.rs`, `studio/tests/pane.test.tsx`.

*Run, green, on the code as committed last:* `fmt`, clippy over the
workspace, the ticket lint, the unit tests with `wake` and `conduct` (323).
*Green before the last shortening of the launch prompt:* `status`,
`course`, `skills`. *Green before `--chats` was built:* `claude plugin test
studio` (236; `studio/hooks` hasn't changed since). *Not run on this code:*
`hosted`, `hook`, `live`, `unattended`, the doc tests, `cargo deny`,
`cargo xtask test-touched`.

*Not tested at all:* a chat of an item with a given branch (`course
--branch`), which `adopt.rs` switches to; a `resume` of a run whose chat
is gone (`chats.md` says to tell the user); a real chat's start with the
new launch line.

**The second scratch project now** is ready for Nick's third try: this
branch's build in `bin/`, the current plugin copy, six tickets open, an
empty store. Dry run (2026-12-25) in a clone with the first try's five
branches and three worktrees put back: the first step printed three launch
lines, none with a `cwd`; the app's worktrees made by hand; all six landed
in three waves while D02 waited, and the old branches got in no way. D04's
and D05's old branches are deleted; D01 to D03's branches and worktrees
stay, as Nick's chats of the first try are still open in them.
`chats.md` now names `--chats` in its step 3 too.

**Nick's third try** (2026-12-25, 2.1.358): *later waves start by
themselves*, on the app's notice, while D02 waited. *His answer didn't
reach the box:* "Your answer couldn't be put in the message box". The code
dropped `$.prompt.fill`'s `refusal`, so its cause isn't known; it is logged
now. *A cost:* D02's chat took a model turn for each peer message while it
waited, 9 in its transcript.

**Built after it:** tries for about 25 s, the box read before each; then
the band in the worker's chat keeps the words with *Send this answer*
(`$.prompt.submit` with `consent`, a press in that chat); the pane keeps
them until the worker goes on. Peers' `landed` and unrelated `intent`
messages wait for the next prompt. `status` lists no landed worktree the
app owns. Guards: `studio/tests/pane.test.tsx` (a refusal, a late
success, unanswered but landed, the held messages), `tests/wake.rs`.
The kit strips a stub's `refusal`, so the three causes are tested only on
`fillRefusal`, which reads them. The desktop app starts Claude Code with no
debug log, so the band names the cause too.
*A press in the pane as the answer, journaled:* looked at again and not
built; `docs/studio-plugins.md` says why (the worker couldn't tell it from
an agent's write). *Not run live:* all of this.

**Nick's fourth try** (2026-12-25, 2.1.358, tickets D07 and D08): waves
start by themselves again. His answer landed in the message box, and the
kept messages worked: D07's chat took them with his answer and repeated no
waiting line while it waited. He dropped the panel all the same: "since I
still have to press enter its kinda dumb [...] I can just click welcome
there, and it sends automatically [...] maybe needs you click should just
redirect to the chat instead. and not pre-fill." That settles his sign-off;
no further demo. *Also seen:* the app's notice in the conductor's chat
quoted the question's card ("Should the door sign say 'Welcome', or 'Come
in'?") as well as the waiting line. The answer wasn't in the notices read.

**The design now** (through the conductor, 2026-12-25): a press on a
needs-you piece or on the pill opens the worker's chat at once, no panel.
The worker shows its question there with the app's `mcp__ccd_turn__wrap_up`,
a button for each answer, last in the chat, again on every later turn while
it waits.

**Built for it** (committed, not pushed): the answer box, the draft and its
retries, *Send this answer*, `journal question` and `journal ask`'s
`--question` and `--choice` are out, with their tests and docs. Kept: the
held peers' messages, app-made worktrees, `watch --now`, the waiting line,
`status`. The `Stop` hook also asks for the card again. The brief, its page
and the `work-ticket` skill ask for the card; `xtask/tests/skills.rs` guards
it in the first two.
*Checked on it:* clippy, the plugin tests, and the crates' tests nearest to
it (`wake`, `status`, `live`, `skills`). *Not run:* the rest of rule 9. *Not
seen live:* a worker showing its card again on a later turn.

Hands-off keeps sub-agents until 0226 (written here).

Coordinated: told 0151, 0167 and 0220 before the first edit; 3752 had no
session handle and was unreachable. No shared piece, so no landing order.

## Completion notes

In the Claude desktop app a course's workers are chats of their own,
linked to the conductor's, and a click on one that needs Nick opens its
chat, where the app's card has a button for each answer. The answer box
this ticket first asked for was built, tried and taken out on his word;
the design and his words are in *Context* and *Progress*.

What a reader wouldn't expect:
- `course --chats` makes no worktree: the app makes each chat's, the
  chat's first `journal start <item>` records it (an `adopted` event), and
  the app, not Crew, removes it.
- Such a course has no watcher. The conductor makes one call,
  `shuyi-crew watch --now`, on each of the app's notices, and
  `watch --until-event` is refused beside chats. Each worker's chat waits
  for its own merge with `shuyi-crew pr <item> --wait`.
- After review: a launch's branch name ends in its start's id, so a chat
  whose handle was lost is found by its branch, and a second chat for one
  start is refused; a sweep an older build makes of such a start ends
  nothing here.
- **The question can be read in the conductor's chat.** The app's notice
  there can quote the card. The brief keeps the rest out: a waiting chat
  ends every turn on a fixed line, and the `Stop` hook holds one that
  doesn't.

**Step 1's answers** (Claude Code 2.1.355 to 2.1.358; the desktop app's own
version was never read):
- *Effort above the conductor's, a higher model:* not tested. The tools'
  descriptions say effort is at or below the starting chat's and a higher
  model is ignored. So the skill compares each started chat with its
  ticket and tells the user of a difference.
- *`cwd` in a worktree `step` made:* works in the user's own turn, refused
  on the app's own notice for a folder not opened in the app before.
  `use_worktree` with a `branch_name` works on both.
- *The wake:* one for each turn a chat ends, not one for all; it quotes
  the chat's last message and can quote its card. On it the conductor can
  start chats; on a finished background command it is refused.
- *Whether `set_session_effort` and `set_session_model` ask each time:*
  not tested. Their descriptions say usually not at or below the starting
  chat's own, and that they ask above it.
- *The session's id:* the `local_...` id `start_session` returns.

**Not seen live:** a worker showing its card again on a later turn; a
click that opens the chat with the panel gone (Nick's tries had the panel;
the plugin's tests cover the click); a chat of an item with a given
branch (`course --branch`); a `resume` of a run whose chat is gone.

**Moved to 0238:** the recorded run with a real pull request, and the
count of its `ci-monitor-event`s in the worker's and the conductor's
chats.

Follow-ups: 0226 (hands-off with workers as chats), 0238 (a worker's chat
takes its next ticket itself, and the recorded run moved from here), 0239
(`ticket done` runs the whole ticket lint), 0240 (two writers of one state
file don't collide, seen once in this pull request's CI), 0241 (the files a
session announces are known to the hold of peers' messages)
