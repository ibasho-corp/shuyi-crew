---
id: "0245"
title: "A finished course is not today's goal in a fresh chat: once all its items landed and none runs, only the chat that conducted it keeps its map, and any other shows an empty studio with one quiet line"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0245 — A finished course is not today's goal

## Context

On 2026-12-26 Nick opened a new chat in a new worktree of Shuyi Engine,
typed `/studio` and then "start a course on engine 0.1.1 release". Until
that course was set, the pane showed the last one: "Today's goal: The
first release, and a quick sound check", 14 of 14 landed, six rooms of
finished work, an empty "Up next" bar and the band "14 of 14 landed".
That course had finished on 2026-12-24. He expects a fresh chat not to
present old finished work as today's goal.

**Why.** `course::now` is the last `course` event with no `course-ended`
after it, and nothing ends a course by itself: `course --end` is a call
someone makes. `status.rs`'s `pane_snapshot` gives every chat of the
clone that course's title, items and groups, and neither asks whether
it is finished nor who asks.

**Not fixed since 0.3.1.** The engine's journal cut just before the new
course (its `E1052`), replayed in a new repository on another branch
with a build of e44a3fab, gives the same goal, 14 landed runs and 6
groups. `origin/main` at 2a572b5b (2026-12-30) has the same code.
It happens in every chat and worktree of the clone, from the last landing until the next
`course` or a `course --end`. The next course replaces it at once, so
only that gap is wrong.

**What other tickets cover.**
- 0110 (done) empties the board with no course in force. A finished
  course is still in force, so that never applied here.
- 0136 (done) counts a replaced course as over, for a
  promise due at `course-end`. Its `nothing_left` needs a fresh plan;
  the pane reads the store alone, so it can't use that.
- 0152 (done) leaves landed items out of its report on groups, and 0227
  (done) changed how rooms are drawn. Neither hides a finished course.

**Whose course it is.** `step` notes its caller's session in the store's
`conductor-session` (`scope.rs`, `note_conductor`). That note alone
won't do: a fresh chat may run `step` before it sets its own course, and
would then own the finished one. The `course` event's `worktree` won't
do alone either: two chats can share a checkout.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/scope.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/course.rs`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/fixtures.ts`, `studio/tests/pane.test.tsx`, `docs/status.md`, `docs/live-state.md`, `docs/studio-plugins.md`, `changelog/0245.md`

**In:**
- **Finished**, one function in Crew, from the journal alone: a course
  in force with at least one item, each landed since the course began
  (`course_start`, as the board counts) and none with an open run. An
  item that joins with `course --add`, one that joins on a landing (0055),
  or a run reopened, makes it unfinished again.
- **Its conductor's session**, kept in the store beside
  `conductor-session`, with the course it is for. `course` (setting one)
  and `course --add` write it with or without `--harness`; `step` writes
  it only while the course is unfinished, so a chat that takes over
  running work becomes its conductor and one that comes after the end
  doesn't. `conductor-session` and `scope amend` stay as they are.
- **Who asks**: `status --pane` takes `--session <id>`, and without it
  reads `CLAUDE_CODE_SESSION_ID`, as `scope.rs` does. The asker is the
  conductor when the ids match. Where either id is missing (an older
  course, another harness), it is the conductor when its checkout is
  the `course` event's `worktree`. With neither, it is not.
- **The snapshot**: for a finished course and an asker who isn't its
  conductor, `goal` is null and `runs`, `groups` and `threads` are
  empty, as with no course, and a new field `last_course` is `{title,
  landed, items}` (`title` through `plain::check`, null when it has
  none). In every other case `last_course` is null and the answer is
  today's. It is in the digest and the schema stays `v1`, as when
  `threads` came.
- **`status --pane`'s prose** and the MCP server's status line follow
  the same snapshot: "Last course: …, 14 of 14 done.", not "The
  course: …".
- **Studio only draws it.** The mod passes its session's id. With
  `last_course`, the pane is 0110's empty studio with one dim line where
  the goal goes, "Last course: The first release, and a quick sound
  check, 14 of 14 done" ("Last course: 14 of 14 done" with no title),
  no "Today's goal" caption, no rooms of finished work, and no band. A
  snapshot without the field (an older `shuyi-crew`) reads as null.
- The docs and the schema's description say the rule.

**Out (do not do):**
- Journaling `course-ended` when the last item lands: it would empty
  the conductor's own finished map, and `--add` could no longer extend
  the course.
- Hiding an unfinished course from other chats: work still runs or
  waits, so they see it as today.
- A drawing of a course being prepared. Until it is set the studio is
  empty and ready; once set, the new course is drawn as today.
- `status` without `--pane`, `plan`, `step`'s answer, the stop hook and
  the end report: what they do with a finished course stays.
- How rooms are drawn and balanced (0227, 0152).

## Implementation steps

A suggested plan.

1. The finished rule and its tests, sharing the board's reading of what
   landed so the two can't differ.
2. The conductor's session: written by `course`, `course --add` and
   `step`; then the match, with the worktree as its fallback.
3. `--session`, `last_course`, the schema, the prose and the MCP line.
4. The mod. Check in a real desktop chat that the id it passes equals
   the `CLAUDE_CODE_SESSION_ID` its commands see. If they differ, make
   both sides use one id and say which in the completion notes.
5. The docs and the changelog entry.

## Acceptance criteria

- [ ] The incident, as a test: a course with every item landed, never
      ended, asked from another session in another worktree, answers a
      null `goal`, no runs, no groups, and `last_course` with its title
      and counts.
- [ ] The same store asked by the conductor's session answers the whole
      finished map with `last_course` null, also from another folder,
      and after another chat ran `step` (a test).
- [ ] Another session in the conductor's own checkout gets the quiet
      answer; with no session recorded or none given, the checkout
      decides (tests).
- [ ] A course with one item not landed, or with all landed and a run of
      one reopened, answers every chat as today; so does a finished one
      once `--add` gives it an open item (tests).
- [ ] A new course set after a finished one is what every chat sees, and
      `course --end` gives the empty board with `last_course` null
      (tests).
- [ ] The pane, on the desktop and in the terminal, draws the one quiet
      line, no "Today's goal", no finished room and no band for a
      snapshot with `last_course`; without the field it draws as today
      (tests).
- [ ] The id the mod passes was compared with the one `course` records
      in a real desktop chat, and the completion notes say what was seen.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit tests of the finished rule: no item, all landed, one waiting, one
  landed with an open run, an item landed only before the course began.
- `crates/shuyi-crew/tests/status.rs`: the snapshot and the prose for
  each case above, checked against the schema. The incident's test is
  the guard.
- `crates/shuyi-crew/tests/course.rs`: which calls record the session,
  and that `step` on a finished course doesn't.
- `studio/tests/pane.test.tsx`: the drawing on each surface, and that
  the mod's call carries `--session`.

**Estimated size:** about 350 lines, more than half of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
