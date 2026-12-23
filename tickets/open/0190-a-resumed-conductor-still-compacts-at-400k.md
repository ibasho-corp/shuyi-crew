---
id: "0190"
title: "A conductor's chat past 400K tokens compacts or says so: the mod's mark of the conductor lasts through a resume, and where the app refuses the mod's compaction the band asks the user to type /compact"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0190 — A conductor past 400K compacts or says so

## Context

Nick asked on 2026-12-21 whether recent Claude Code features make some
of ours obsolete. Claude Code compacts by itself at a window it calls
the auto-compact window, and 0122's `studio/hooks/compact.ts` compacts
the conductor's chat at 400K tokens. Nick's rule: the main chat
compacts at 400K whatever the model.

**What the built-in does** (code.claude.com/docs/en/model-config, read
2026-12-21). On `auto` the window is 400K on today's 1M models, and
compaction runs near 367K. `/autocompact` saves a size per model, for
every session on that model. A window can't be set for the conductor's
chat alone from inside it: the saved size is the user's, `--autocompact`
is for a terminal launch, and sub-agents inherit either one.

**The two divide the work:**
- window of 400K or less: the built-in compacts first and ours has
  nothing to do;
- a larger window (a size of 1M saved for a model, or a chat resumed
  past 400K, which the docs give 1M until it compacts): the built-in
  waits until about 967K, and ours is there to compact at 400K.

**In the Claude desktop app ours can't.** During 0143's run
(2026-12-22) a one-time mod called `$.session.compact()` there and was
refused: "not available in a headless (-p / SDK) session yet" (Claude
Code 2.1.354). Shuyi Studio's mod makes the same call; its own refusal
wasn't seen, and it would show nowhere, as the `catch` in
`compactConductor` (`studio/hooks/register.tsx`) drops every error. So
in the app, where Nick's conductor runs, only the built-in compacts,
and with a larger window the chat runs on to about 967K unless he types
`/compact`, with nothing telling him to. 0143 corrected the docs and
`compact.ts`'s opening; the behaviour is left for here.

**The mark is lost on a resume.** The mod knows the conductor by the
`isConductor` atom, set when the `conduct` skill runs. It is written
without `lasts: "transcript"`, which is what brings a value back on a
resume (Claude Code 2.1.353's mod reference, *plugin-authoring*). So by
that text a resumed conductor's chat is no longer marked, and the mod
neither compacts nor, after this ticket, says anything, in the very case
(a chat resumed past 400K) it is there for. No run has shown it yet.

0143's criterion "the user typed no `/compact` or `/clear` in the
recorded run" was moved here: Nick had to type it, because the forced
compaction was tried through the refused call.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/compact.ts`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/compact.test.tsx`, `docs/course.md`

**In:**
- The conductor's mark is written with `lasts: "transcript"`, so it
  comes back when the chat is resumed and is gone after `/clear`. A
  fork of the conductor's chat carries it too, and that is fine: it is
  the same conversation.
- **A refused compaction is said.** The mod keeps the error of its
  call. When the call isn't available where it runs, or fails at two
  turns' ends in a row, the band says in one line that this chat is past
  400K tokens and that typing `/compact` shortens it. The line goes once
  the context is under the point again, and can be hidden. Nothing is
  written into the chat.
- `docs/course.md` (*The conductor's own context*) says what the user
  sees there.
- `CONDUCTOR_COMPACT_TOKENS` stays 400,000 for every model.

**Out (do not do):**
- Another way to compact in the desktop app: none is known (a `/compact`
  sent from another session arrived as plain text, 0143).
- Writing any Claude Code setting, or changing a worker's window.
- Codex and Grok Build: 0172.

## Implementation steps

1. In the desktop app, see what Shuyi Studio's own call answers, and
   whether the mark comes back after a resume. If the call works there
   by now, or the mark does come back, keep the test, change nothing for
   that part, and say so in the completion notes.
2. The mark, the refusal's line, their tests, the docs.

## Acceptance criteria

- [ ] After a resume, a chat that ran the `conduct` skill asks to
      compact at the end of its next turn at 400K tokens or more,
      without the skill run again; a resumed chat that never ran it
      doesn't (a test each).
- [ ] A worker's session, started fresh or resumed, is never marked.
- [ ] With the call refused as the desktop app refuses it, the band says
      the line at that turn's end; one failure of another kind says
      nothing, a second in a row does; the line goes once the context is
      under the point (a test each).
- [ ] With the built-in having just compacted, a turn's end asks for no
      second compaction (a test).
- [ ] A conductor's chat in the desktop app, on the default window, was
      seen to compact with nothing typed; the completion notes give the
      date and the size it compacted at.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/compact.test.tsx`: the resume, marked and not; the
  refused call and the one-off failure; no second compaction after the
  built-in's.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, a `Follow-ups:`
line and a `Guard:` line.)*
