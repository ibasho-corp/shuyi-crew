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
completed: 2026-12-30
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
past 400K tokens. Type /compact to shorten it." no longer comes, in a
course of sub-agents or of chats: the chat is compacted instead. No word is
new.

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
  plugin as its origin. So the mod runs none in a course of chats.
- **In a course of chats it compacts too, with nothing typed, and the next
  worker's chat still starts** (Nick, 2026-12-30: "feels like a blocker I
  want u to sort this out use the latest mod APIs and do research").

**Out (do not do):**
- Another compaction point, or a change to the user's own Claude Code
  settings.

## Implementation steps

1. The chain's question, in the app.
2. The call, its tests, the docs.

## Acceptance criteria

- [x] With `$.session.compact()` refused as the app refuses it, a
      conductor's chat past the point is compacted with nothing typed, and
      the band says nothing (a test).
- [x] The notes say what the app does with the next start after such a
      compaction. *(After a `/compact` of the mod's: what the app's written
      rule makes of it, not tried, as the mod makes none in a course of
      chats. After Claude Code's own: it starts the next chat, seen.)*
- [x] In a course of chats the conductor's chat is compacted past the point
      with nothing typed, and no turn is added: the turn it happens in keeps
      its origin (tests, and a live `claude -p` run).
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/compact.test.tsx`: the refusal, then the command; both
  failing.

## Completion notes

**Done.** Past 400K tokens the conductor's chat is compacted in the desktop
app with nothing typed. The band's line comes only when that failed.
- **Workers that are sub-agents:** where `$.session.compact()` isn't
  available, the mod runs `/compact` at the end of the conductor's turn.
- **Workers that are chats:** the mod sets
  `CLAUDE_CODE_AUTO_COMPACT_WINDOW` to 400K for the conductor's own process
  (`$.env.set`) while that course is set, and puts it back after. Claude
  Code then compacts near 367K, inside the turn under way, before its next
  request.

**Why not `/compact` there.** In `claude -p` with the app's stream of
messages (Claude Code 2.1.353, 2026-12-28) a `/compact` a plugin ran gives
the host a `result` of its own, `origin: {"kind": "plugin"}`. The app's
instructions to a chat allow a start only on the user's own turn, or on a
`<side-sessions-event>` turn "right after the user's own turn here (or
another such turn)", so the notice after a plugin's turn could start none.

**What the research found** (Claude Code 2.1.352 to 2.1.358, its docs and
changelog, 2026-12-30). `$.session.compact()` runs only between turns, and
rejects while one runs; the mod API has no call that compacts inside a
turn. Only Claude Code's own compaction does, and its window can be set by a
user or project setting, a launch flag, or the variable. The variable wins
over the others, and `$.env.set` changes it for one running session.

**Seen live**, in throwaway `claude -p` sessions:
- a probe mod (2.1.358): the window read 1M from the user's settings, then
  100K from the variable at once, and 1M again once unset;
- this mod with its point at 100K, in a course of chats: six compactions,
  each inside a turn. No `result` was added, the turn that stood for the
  app's notice kept its own origin, and nothing was typed;
- before, with the point at 10K and no course: compacted by the command,
  57K to 24K tokens in 8.0 s.

**Seen in the app** (2026-12-30, Claude Code 2.1.358, Opus 5.6): a
throwaway folder without the mod, its local settings giving the same
variable a low value, and nothing typed after the first message.
- At 150000: four automatic compactions (116,180 to 120,931 tokens). Chat B
  was started on the app's notice after three of them in that same turn,
  chat C on the next notice after the fourth, and both reported back.
- At 120000 the run stopped with "Autocompact is thrashing" (the context
  filled up again within 3 turns of a compaction, 3 times in a row): a chat
  in the app starts at about 98K tokens, too near that limit.

The mod sets 400K and nothing lower: compacting near 367K, a chat that
starts at 98K would have to take in some 270K tokens within 3 turns, 3 times
in a row, to stop that way.

**Still not seen:** the mod's own `$.env.set` in a real course of chats in
the app. It was seen in `claude -p` only.

**Choices a reader wouldn't expect.**
- The mod learns of a course of chats from Crew: `status --pane` has a new
  `chats`, `true` or left out, so the change reaches both crates. With no
  answer it runs nothing.
- A window already at 400K or lower is left as it is.
- The mod's `session.compact` hook tells Claude Code's own summary of a
  conductor's chat what to keep, but not when a summary made ahead
  (`precompute`) is held, as that one was told already. No session here
  made one ahead, so that path is only tested.
- A `/compact` that a hook blocks throws nothing and only answers with
  text, so the mod counts one as done only once `session.compact` was heard.

Follow-ups: none
