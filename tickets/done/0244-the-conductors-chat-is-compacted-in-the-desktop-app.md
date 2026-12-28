---
id: "0244"
title: The conductor's chat is compacted at 400K in the Claude desktop app too, by the command its refusal names
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0238"]
nick_input: sign-off
completed: 2026-12-28
---

# 0244 — The conductor's chat is compacted at 400K in the desktop app too

## Context

Shuyi Studio compacts the conductor's chat past 400K tokens (0122) with
`$.session.compact()`. The Claude desktop app refuses that call ("not
available in a headless (-p / SDK) session yet: compaction here runs inside
a turn (a /compact prompt)"), so there the band asks the user to type
`/compact` (0190).

0238 found that `$.command.run({ command: 'compact', args })`, the
engine's own call for a slash command, works where the other is refused:
seen in `claude -p` sessions, Claude Code 2.1.353, 2026-12-26. Its first
use is a worker's chat between two items.

**Ready on landing:** 0238's recorded run showed that the app itself takes
the call (2026-12-27, Claude Code 2.1.358: two workers' chats, 21 and 25 s
from 138K and 129K tokens), and 0238 is its only blocker.

## Nick input

`sign-off`: past 400K tokens in the desktop app, the line "This chat is
past 400K tokens. Type /compact to shorten it." no longer comes in a course
of sub-agents: the chat is compacted instead. No word is new.

## Scope

**Touches:** `studio/hooks/compact.ts`, `studio/hooks/register.tsx`, `studio/tests/compact.test.tsx`, `docs/course.md`, `studio/README.md`, `studio/types/index.d.ts`, `studio/skills/conduct/SKILL.md`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/tests/status.rs`, `docs/status.md`, `changelog/0244.md`

**In:**
- Where `$.session.compact()` isn't available, the mod runs `/compact`
  with the same instructions. The band's line stays for a call that fails.
- In a course of chats the compaction must not break the chain of the
  app's own notices, in which alone it lets the conductor start chats
  (`studio/skills/conduct/references/chats.md`): find out first whether a
  command a plugin ran counts as another kind of turn. If it does, say so
  here and change nothing for such a course.
  **It counts as another kind of turn** (2026-12-28): Claude Code reports
  the `/compact` a plugin ran to its host as a turn of its own, with the
  plugin as its origin. So nothing changes for a course of chats.

**Out (do not do):**
- Another compaction point, or a Claude Code setting.

## Implementation steps

1. The chain's question, in the app.
2. The call, its tests, the docs.

## Acceptance criteria

- [x] With `$.session.compact()` refused as the app refuses it, a
      conductor's chat past the point is compacted with nothing typed, and
      the band says nothing (a test).
- [x] The notes say what the app does with the next start after such a
      compaction. *(They say what the app's written rule makes of it. No
      start was tried in the app, and in a course of chats the mod now
      makes no such compaction.)*
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/compact.test.tsx`: the refusal, then the command; both
  failing.

## Completion notes

**Done.** Past 400K tokens, where `$.session.compact()` isn't available,
the mod runs `/compact` with the same instructions at the end of the
conductor's turn. The band's line comes only when that failed at two turns'
ends in a row, or in a course of chats, as before.

**The chain's question.** In `claude -p` with the app's stream of messages
(Claude Code 2.1.353, 2026-12-28) a `/compact` a plugin ran gives the host a
`result` of its own, `origin: {"kind": "plugin"}`, `num_turns: 0`; in the
transcripts of 0238's run in the app its lines have that same origin. The
app's instructions to a chat allow a start only on the user's own turn, or
on a `<side-sessions-event>` turn "right after the user's own turn here (or
another such turn)". By that rule the notice after such a compaction comes
right after a plugin's turn, and its starts are refused. **Not seen in the
app:** no start was tried there after one, and how it draws the command
wasn't looked at.

**Seen live**, in throwaway `claude -p` sessions with a copy of this mod
whose point was 10K tokens:
- no course: refused, then compacted by the command, 57K to 24K tokens in
  8.0 s, nothing typed, and no second time at the next turn's end;
- a course of chats: not compacted;
- Crew's `status --pane` failing: not compacted.

**Choices a reader wouldn't expect.**
- The mod learns of a course of chats from Crew: `status --pane` has a new
  `chats`, `true` or left out, so the change reaches both crates. The runs'
  handles don't say it between two waves. The mod asks afresh, and with no
  answer runs nothing.
- A `/compact` that a hook blocks throws nothing and only answers with
  text, so the mod counts one as done only once `session.compact` was heard.

Follow-ups: none
