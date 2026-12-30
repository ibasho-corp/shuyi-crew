---
id: "0262"
title: "The main chat takes no turn for a notice that needs nothing: a worker that only waits on its own background work, and CodeRabbit's comment that it won't review; each is counted, and what it said goes with the next real turn"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-28
---

# 0262 — No turn for an empty notice

## Context

Nick, 2026-12-28: "Which ticket will make it so you no longer need to
emit a response? Do that so you don't have to spam "."" No open ticket
did. This is the part Shuyi Studio's mod does; 0263 is the part of Shuyi
Crew's watcher.

**What makes the dots**, counted in the main chat's own transcript,
2026-12-21 to 28: 864 replies that say only "·", each a turn that reads
the whole chat again (340 million cached tokens together). On 2026-12-28
alone 46, 12 million tokens:

| The notice before the dot | 21 to 28 Dec | 28 Dec |
| --- | --- | --- |
| A linked chat finished a turn | 253 of 356 | none came |
| A background command ended (mostly the watcher) | 218 of 319 | 18 of 25 |
| `Agent "…" is waiting on its own background work` | 157 of 344 | 13 of 32 |
| A sub-agent's hand-back | 99 of 256 | 1 of 9 |
| The app's event for a CodeRabbit comment | 91 of 95 | 11 of 11 |

("n of m": m came, n were answered with only a dot.) This ticket takes
the third and fifth rows, 0263 the second. The others are real reports.

**Tried on 2026-12-28** in throwaway `claude -p` sessions with a small mod
loaded by `--plugin-dir`, on Claude Code 2.1.353, and the combination
again on 2.1.358, the build inside the desktop app:

- *A worker that only waits.* `agent.report` fires for it, with
  `e.text` exactly `This agent has not reported yet: it is waiting on its
  own background work and will deliver its report through SubagentHandback
  when that finishes.` and a line end. A hook that returns `{ consumed: '<why>' }`
  stops it: no notice, no turn, no line in the output. The agent went on,
  and its real report came 13 s later and started a turn as always.
- *Any other prompt.* `prompt.submit` sees it before its turn. `{ drop:
  '<why>' }` starts no turn and calls no model (`num_turns: 0`, the same
  cost before and after). The text, kept and passed as `context` with the
  next prompt, was read by the model and quoted back whole. That next
  prompt may be a worker's hand-back, not only a person's message.
- *A drop leaves one line*, `Prompt dropped by a hook: <why>`. A
  `session.append` hook on the door `notice` can reword it (tried: `Kept
  for the next turn: CodeRabbit on #1`), not remove it: emptied, it reads
  `(no content)`. `agent.report` leaves none, so it is used where it can be.
- *Who sent it.* A message marked as typed by a person, as the app marks
  Nick's, has `e.origin.kind` `composer`; one with no mark, as the
  transcript shows the app's `<ci-monitor-event>`, has `sdk`; a hand-back
  has `peer`; a background task's end `task-notification`.
- *Ending a turn with no text* is no way out: Claude Code then asks once
  more ("Your previous response had no visible output. Please continue…"),
  a second model call. The dot is the cheapest reply there is.
- *The second notice after a hand-back* starts no turn any more in either
  build: Claude Code keeps it for the next one. Nothing to do.

**Only the desktop app can show**: how it draws the dropped prompt's line,
whether its `<ci-monitor-event>` arrives as `sdk` there, and whether an
empty drawing of a "·" reply leaves a gap (`ui.render` of
`AssistantMessage` is documented for every surface; not tried). So the
last two pieces below fall away, each alone, if the app doesn't allow them.

The mod already keeps a peer's message for a worker's next turn this way
(0097: `heldPeers`, `canHold`, `heldWords`).

**Side by side:** with 0263, which shares no file but `docs/course.md`.
0227, 0244 and 0166 change `register.tsx` too: the second merges the first
in.

## Nick input

**Sign-off:** look at the main chat during a course. While a worker waits
on its own background work, nothing appears. When CodeRabbit says it won't
review, there is one short line and no reply. No reply is only a "·".
Say whether that one line is fine.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/notices.ts`, `studio/tests/notices.test.tsx`, `studio/types/index.d.ts`, `studio/README.md`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/live.rs`, `docs/course.md`, `docs/live-state.md`, `changelog/0262.md`

**In:**
- **Where.** Only in a chat that ran the conduct skill (`isConductor`)
  while Crew runs there and its last snapshot has a course in force or a
  run open. Anywhere else each hook is `next(e)`.
- **A worker that only waits**: `agent.report` with no `parentAgentId`,
  `status` `completed`, and a text that, trimmed, *equals* the sentence
  above. It is consumed. An agent that wrote anything of its own, a
  question or an interim result, gets through, as does `failed` and
  `stopped`.
- **CodeRabbit's "no review" comment**: `prompt.submit` with
  `origin.kind` `sdk`, no `turnId` and no attachments, whose text is one
  whole `<ci-monitor-event>` (the app's own `<system-reminder>` before it
  allowed), which reports exactly one new comment and nothing else (no
  failed check, no conflict), from `coderabbitai[bot]`, holding its marker
  `skip review by coderabbit.ai`. 80 of the last week's events were this
  one; a comment with findings, or two comments, gets through.
- **Counted.** Before it holds one, the mod runs `shuyi-crew journal held
  <kind> --from <agent id or #pull request>`, with `<kind>` `worker-waits`
  or `no-review`: a new event `notice-held`, which wakes nobody.
  `shuyi-crew journal held` alone prints the count of each kind since the
  course began. If the call fails or takes over 10 s, the notice gets
  through, and the mod keeps why, drawn nowhere.
- **Handed over.** With the next prompt that enters, whoever sent it, the
  dropped event's whole text goes as `context`, under one line that says it
  was kept and needs no answer; the waiting workers are one line with their
  number. Kept with the chat until handed over, so a reload loses none.
- **The line a drop leaves** reads `CodeRabbit won't review #228.`
- **A "·" that is still written**: in such a chat, a reply whose whole text
  is `·` or `.` is drawn as nothing on the desktop app. The stored message
  stays.
- **In doubt it gets through**: each hook has a `.catch` that calls
  `next(e)`, and a sentence or marker that a new build words differently
  simply matches nothing.

**Out (do not do):**
- Holding a hand-back, a failure, a question, a permission prompt, a
  message from Nick, a linked chat's report or another chat's request.
- Failed checks and merge conflicts the app reports, whosever pull request
  it is.
- The end of the watcher: 0263 makes it end less, which needs no hiding.
- Turning Auto-fix or its comments off for a pull request: Nick keeps both on.
- Codex and Grok Build (`AGENTS.md` rule 3).

**Estimated size:** about 150 lines of the mod, 80 of Crew, and the tests.

## Implementation steps

1. First, in the desktop app with a throwaway mod: log `origin.kind` of a
   real `<ci-monitor-event>` and of a typed message, drop one, and draw a
   "·" as an empty `Box`. Leave out the piece the app doesn't allow, and
   say so in the completion notes.
2. `journal held` and its event.
3. The two tests of a notice in `notices.ts`, pure, over real texts from a
   transcript with names and ids replaced.
4. The hooks, then the hand-over beside `heldPeers`.

## Acceptance criteria

- [x] In a conductor's chat, the waiting sentence is consumed and counted;
      the same agent's later report gets through unchanged.
- [x] Each of these gets through, a test each: the sentence with one more
      word, a `failed` agent, a sub-agent's own sub-agent, a hand-back, a
      `<ci-monitor-event>` with a failed check, with a conflict, with two
      comments, with a CodeRabbit finding, and the event's text typed by a
      person (`composer`).
- [x] The same notices in a chat that isn't the conductor's, in one with no
      run, and in a repository with no `shuyi-crew.ron` get through.
- [x] `shuyi-crew journal held` failing, slow or missing: the notice gets
      through.
- [x] A dropped event's text is in the next prompt's `context` once, also
      after the mod reloads, and stays kept when that prompt is dropped.
- [x] `shuyi-crew journal held` prints the count per kind, and a
      `notice-held` ends no watcher and continues no turn.
- [ ] ~~In a real course in the desktop app: the notices held, with the number of "·" replies per notice before and after, in the completion notes.~~
      (not done: dropped, only the Claude desktop app shows it, in a chat
      that has the mod: it is what the sign-off looks at)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/notices.test.tsx`: the cases above.
- `crates/shuyi-crew/tests/live.rs`: `journal held`, its count, and a
  watcher that doesn't end on it.

## Completion notes

**Done:** as in Scope, but for these:

- **CodeRabbit's comment has two wordings**, for a repository with too few
  stars and for a draft; both are held. A third reason under the same
  marker gets through.
- **An event behind a reminder of the app's gets through**, where Scope
  allowed one. In the transcripts of 21 to 28 December, 23 of the 79
  events with this comment had such reminders, and each time one of them
  told of a linked chat that ended a turn, once one that waited for Nick.
  Of the other 56 the mod holds 55; the last also told of a failed check.
- A report that other agents wait for too (`copiedTo`) gets through.
- At most 80,000 characters are kept, as Claude Code keeps no value past
  100,000 with a chat; past that a notice gets through.
- A course with no title and no open run reads as none in the pane's
  answer, so nothing is held there.
- The dot is drawn as nothing in any chat that ran the conduct skill,
  after the course too, so that old dots don't come back.

- **The first try in the main chat (2026-12-30) held nothing.** Its Crew had
  no `journal held` yet, and then the chat had no conductor's mark: it had
  loaded the conduct skill on 20 December, the lasting mark came with 0190
  on 23 December, and only the skill's load wrote it. Once the skill was
  loaded again, the next event (#235) was held. Now Crew's pane answer names
  the session that last ran `step` (`conductor`), and the mod marks its own
  chat by it at each reading. The session is used and not the course's
  `worktree`, as a second chat may be open in that folder.
- **A third notice is held**: that an agent stopped whose report had come as a
  message before it. Mostly Claude Code itself writes that notice to the chat
  with no turn (`queueTranscriptOnly` in the transcript, 149 plain ones to
  30 December), so there is nothing to hold and `worker-reported` counts
  none. It took a turn 13 times: when the agent stopped with work still
  running, or stopped once more after its report. That one comes by
  `prompt.submit` (`task-notification`, no `turnId`) once the report's own
  turn ended; a throwaway session of 2.1.353 showed that order, and the drop
  with no turn. `agent.report` has the report's own text and is never held
  for it. The notices that also told of a refused second report or a late
  message get through.
- One line goes with the next prompt for each event held, and not its whole
  text of some 90 lines as Scope had it: the rest is fixed text.
- **The count has 10 s, not 3.** On 2026-12-30, while another worker's tests
  ran, one notice of 22 got through; `journal held` took up to 4.4 s then. In
  a throwaway session of 2.1.353 hooks that waited 12.5 s (`agent.report`)
  and 15.1 s (`prompt.submit`) for a `$` call were still heard. `--by` keeps
  a late Crew from counting what got through, and `letThrough` keeps why one
  did ([`course.md`](../../docs/course.md)).
- **Merged with 0263, a held notice woke the main chat through the watcher**:
  0263 ends a wait on any kind not in `QUIET` (`watch.rs`), and `notice-held`
  was not in it. It is now, and it is the only kind this ticket adds. It is
  left out of the watcher's count, as `journal held` counts it. 0263's
  `every_kind_is_acted_on_or_quiet` fails for a kind in neither list; #231's
  checks had run before 0263 was on `main`.
- A preview loads the mod alone, so `land` and `preview` say when the
  branch changes Shuyi Crew too.

**Guard:** `studio/tests/notices.test.tsx`, "a chat that Crew says conducts
holds both back, the skill not loaded since the mod did", and
`the_pane_names_the_session_that_conducts` in `crates/shuyi-crew/tests/status.rs`.

**Unverified:** whether a dot drawn as nothing leaves a gap in the desktop
app. Seen there: a dropped event arrives with the origin `sdk` and leaves
the short line.

Follow-ups: 0263 (the end of the watcher, the other half)
