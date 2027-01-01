---
id: "0270"
title: "A press on \"needs you\" always leads to the question: where its worker has no chat to open, Studio shows the question itself, with a button for each answer"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0270 — A press on "needs you" shows the question

## Context

Nick, 2026-12-30, on a Shuyi Engine course with the installed Studio
0.3.1:

> clicking the needs you on engine's session doesn't actually open it and
> only puts a prefilled msg in chat box

The band said "1 needs you". The press left "…: its worker can't be
opened, as the app no longer lists its session or refused to open it."
under the map, and `open the session of …` in the message box.

**What happened**, from that project's journal (item `engine#3448`, start
E3208): its worker was a sub-agent of the main chat. It ran `journal ask`
(E3215, 13:34:33 UTC), handed its question back seven seconds later and
ended. The main chat then asked the question in its own words. Three hours
later it was unanswered, far up a chat that about 25 other items had gone
on in and that had been compacted since.

**Why the press fails**, in the code:

- **There is nothing to open.** The app drops an ended sub-agent from its
  tasks list, so `$.ui.view` is denied (`UiViewResult`), and the split view
  knows no sub-agent. `open()` in `studio/hooks/register.tsx` then drafts a
  request that the main chat open the session, which it can't do either.
- **The line doesn't help.** `whyClosed()` in `studio/hooks/model.ts` says
  why nothing opened, not where the question is.
- **Studio can't show the question.** The `ask` event holds only the item
  and its start.
- **The skill has no way to answer.** `references/journal-events.md` tells
  the main chat never to ask a worker's question. That is right for a
  worker with a chat of its own. A sub-agent that has ended can be answered
  nowhere else.

**A fix that didn't hold: 0208** (after 0186 and 0173). It made the button
lead to the piece and say why it can't be opened, and its Context names
this very case, a helper that asks and ends. The words it left lead
nowhere. 0097 (0.4.0) fixes it only where each worker is a chat of the
desktop app. A course of sub-agents, a hands-off course before 0226, the
terminal and a chat that was closed since still end here.

**0097's answer box, and why this isn't it.** 0097 built an answer box in
the pane and Nick dropped it (2026-12-25): "since I still have to press
enter its kinda dumb [...] maybe needs you click should just redirect to
the chat instead. and not pre-fill." So nothing in the pane answers a
worker's own chat today, and that stays: a press still opens it. The box
needed Enter because no mod can submit to *another* session as its user.
An ended sub-agent is answered in the main chat, which is the pane's own,
and there a press can send words at once as the person's
(`$.prompt.submit` with `asUser` and `consent`, as the "How much I ask
you" stops do through `say()`). So this ticket shows a question with
buttons that send, only where there is no chat to open, and it puts
nothing in the message box. Nick's sign-off decides whether that is right.

**Other tickets:** none covers this. 3751 (a waiting item's question as
data), 0051 (its context, effects and age) and 3712 (routing by level) are
later features on 3751's own `wait`; 0260 is about pull requests. 0262
(pull request #231, open on 2026-12-30) and 0260 edit the same Studio
files: start from a `main` that has them, or merge the second.

**Ready on landing:** it repairs what is on `main`, and nothing has to
come before it.

## Nick input

**Sign-off:** in the desktop app, in a course whose workers are
sub-agents, with the pane closed, then open:

1. One worker has asked and ended. Press "1 needs you", then its desk. Do
   you see the question at once, and does one press on an answer send it?
2. The same for a question with no set answers, and for one whose worker
   recorded no text.
3. A worker that has a chat of its own: the press opens that chat, as now.

Say whether the words are right and whether the question is in the right
place.

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/live.rs`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/types/index.d.ts`, `studio/tests/fixtures.ts`, `studio/tests/pane.test.tsx`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`, `docs/live-state.md`, `docs/status.md`, `docs/course.md`, `docs/studio-plugins.md`, `studio/README.md`, `changelog/0270.md`

**In:**

- **The journal keeps the question.** `shuyi-crew journal ask <item>
  --question <text> [--choice <answer>]...`:
  - at most 1000 bytes of question, and 4 choices of 80 bytes each. A
    longer one is refused, naming the limit, and writes nothing;
  - refused too: a credential (0028's check), and an item id, branch or
    path (`plain::check`), as the user reads this text;
  - both are optional fields of the `ask` event, so old events still read
    and an older skill's bare `journal ask <item>` still works. It then
    says in one line that the user can't see the question, and names the
    flag. A second `ask` on an open one replaces its text.
- **`shuyi-crew journal question <item>`** prints the open question and its
  choices, from any worktree of the clone, so the main chat can still give
  it after a compaction. With none open it says so.
- **The pane's snapshot carries it.** A run with an open `ask` gets
  `question: { ask, text, choices }`: `ask` is the event's id, a key never
  drawn, and `text` is null where the worker gave none. The field is absent
  otherwise, and Studio reads a Crew without it as `text: null`.
- **What a press does**, on the pill and on a desk alike, through the one
  `press()`:
  1. The worker has a place where the user can answer: open it, as now.
     That is a chat of its own, or in the terminal a sub-agent still
     listed. In the desktop app a sub-agent's transcript is read-only, so
     it doesn't count, listed or not.
  2. Otherwise, or when opening fails: show the question in the pane, at
     its top by the sign-off lines, opening the pane if it is closed. It
     reads "Needs you: <title>", the question, and a button for each
     choice. A press on one sends `My answer on <title>: <choice>` at once.
     The last button, "Another answer", puts `My answer on <title>: ` in
     the message box, for the person to finish; it is the only thing here
     that drafts, and with no choices it is the only button, "Answer".
  3. No text recorded: "<title>: its question is further up in this chat."
     and one button, "Ask me again", which sends `Ask me the question on
     <title> again.`
- **Answered meanwhile.** Each press on an answer reads the snapshot
  again first. If that `ask` is no longer open, nothing is sent, and the
  line says "<title>: already answered." The shown question goes as soon as
  a snapshot has it answered, or has another in its place.
- **Sent once.** After a press the buttons give way to "Answer sent", and
  the pill stops counting that question. If the main chat's turn with the
  answer ends and the `ask` is still open, both come back.
- **Only the main chat's pane has the buttons.** In any other session's
  pane the question is shown with "Answer it in the main chat.", as a press
  there would send the words to the wrong chat.
- **No press asks the main chat to open a session.** The draft `open the
  session of …` goes, for every worker and not only one that asks. Where
  no question is open, the line under the map stays the whole answer.
- **The terminal's pane** shows the same words and buttons. Its line "its
  worker asks in its own session" goes where that isn't so.
- **The skills say how to ask and how to answer:**
  - *The worker* (`conduct.rs`, `worker-brief.md`, `work-ticket`): `journal
    ask` takes the whole question, as the user should read it, and each
    answer it offers. A worker with a chat of its own shows the app's card
    too, as now.
  - *The main chat* (`journal-events.md`, `course.md`, `SKILL.md`): a
    worker with a chat of its own is still never asked for here. For an
    ended sub-agent, show its question once, in the words of `journal
    question`, never reworded, and leave its run open. On the user's answer,
    typed or pressed, resume that worker with the user's exact words in the
    same turn; if it can't be resumed, start a successor on the same run
    whose brief holds the question and the answer. It runs `journal
    answered`. On "Ask me the question … again", show it again; with no text
    recorded, get it from the worker.
  - Hands-off is unchanged: nothing is asked there.

**Out (do not do):**

- A text box in the pane, or any answer from it to a worker's own chat.
- The question's context, each answer's effect, its age, and a way back to
  the turn that asked it (0051).
- `wait`, posted questions and revisions (3751); routing by level (3712).
- Showing the question's text in the band or a toast.
- Work items held for the user with no run open (`emptyDeskDraft`).

## Implementation steps

1. The `ask` event's fields, the command's flags and refusals, `journal
   question`, and the snapshot's field, with both schemas.
2. In `model.ts`, one pure function that says for a run what a press does
   (open, show the question, show that it has no text, or say why not), so
   the pill, the desks and the terminal can't differ. Check first how
   Studio tells a worker's own chat from a sub-agent: Crew reads a `local_`
   handle as a chat (`now::in_a_chat`).
3. `press()` and the pane's question; then remove the draft.
4. The brief and the skills, then the docs. Add a line to 3751 and 0051, if
   still open, that `ask` has these fields, so they extend them and add no
   second kind.
5. Try it live in a course of sub-agents in the desktop app: the types
   don't say whether a sent answer waits for a turn under way. Then the
   sign-off.

## Acceptance criteria

- [ ] With a worker that asked with choices and ended, a press on the pill
      and one on its desk each show its question and choices, and leave the
      message box empty. A press on a choice sends that answer once, as the
      user's words.
- [ ] A question with no choices, and an `ask` with no text (an old event,
      an older Crew's snapshot), show as in Scope.
- [ ] A worker's own chat still opens on the press, with nothing shown or
      drafted. When opening it fails, the question is shown.
- [ ] A press on an answer to a question that has been answered since
      sends nothing and says so.
- [ ] No press on any run drafts a request to open a session.
- [ ] `journal ask` refuses a question or a choice over its limit, a fifth
      choice, a credential and an item id, and writes no event. A bare one
      is accepted, with its one line.
- [ ] The worker's brief tells it to give the question and its choices, and
      the conduct skill says how an ended sub-agent's question is answered.
- [ ] No item id, session id or event id is in anything the pane draws or
      sends.
- [ ] Nick has seen it and said yes.
- [ ] The checks in `AGENTS.md` rule 9 and `claude plugin test studio` pass.

## Tests required

- `crates/shuyi-crew/tests/live.rs`: `journal ask` with text, with none, a
  second one, each refusal; `journal question` with one open and none.
- `crates/shuyi-crew/tests/status.rs`: the snapshot with text, without, and
  once answered.
- `studio/tests/pane.test.tsx`: the guard against its return, a table of
  every kind of worker that can need the user (its own chat, one that
  fails to open, a sub-agent listed and one ended, on the desktop and the
  terminal) with and without text: each press opens a place to answer or
  shows the question with a button. Also: answered meanwhile, sent once,
  the buttons' return, another session's pane.
- `xtask/tests/skills.rs` and `crates/shuyi-crew/tests/conduct.rs`: the
  skills' and the brief's lines.

**Estimated size:** medium, about 500 lines of code without tests.

## Completion notes

*(Filled in by the session that completes the ticket, with a `Guard:`
line.)*
