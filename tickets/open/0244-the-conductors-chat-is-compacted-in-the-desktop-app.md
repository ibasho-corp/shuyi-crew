---
id: "0244"
title: The conductor's chat is compacted at 400K in the Claude desktop app too, by the command its refusal names
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0238"]
nick_input: none
completed:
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

`None.`

## Scope

**Touches:** `studio/hooks/compact.ts`, `studio/hooks/register.tsx`, `studio/tests/compact.test.tsx`, `docs/course.md`, `studio/README.md`

**In:**
- Where `$.session.compact()` isn't available, the mod runs `/compact`
  with the same instructions. The band's line stays for a call that fails.
- In a course of chats the compaction must not break the chain of the
  app's own notices, in which alone it lets the conductor start chats
  (`studio/skills/conduct/references/chats.md`): find out first whether a
  command a plugin ran counts as another kind of turn. If it does, say so
  here and change nothing for such a course.

**Out (do not do):**
- Another compaction point, or a Claude Code setting.

## Implementation steps

1. The chain's question, in the app.
2. The call, its tests, the docs.

## Acceptance criteria

- [ ] With `$.session.compact()` refused as the app refuses it, a
      conductor's chat past the point is compacted with nothing typed, and
      the band says nothing (a test).
- [ ] The notes say what the app does with the next start after such a
      compaction.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/compact.test.tsx`: the refusal, then the command; both
  failing.

## Completion notes
