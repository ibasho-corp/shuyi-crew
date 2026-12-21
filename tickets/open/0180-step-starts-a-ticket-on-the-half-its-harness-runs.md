---
id: "0180"
title: "`step` starts an engine ticket: the model list knows today's words, and a pair needs only the half its harness runs"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0180 — `step` starts a ticket on the half its harness runs

## Context

The recorded run on Shuyi Engine (0143, 2026-12-20 to 21; its record is
`D:\shuyi-engine\.worktrees\crew-0143-record.md`, *0.3.0 blockers*)
started none of its six tickets through `step`:

- "model word `sonnet-5.5` / `gpt-6.2-sol` isn't in harnesses.ron". The
  compiled-in list (`crates/shuyi-crew/harnesses.ron`) knows `opus-5.5`,
  `sonnet-5`, `gpt-6.1-sol` and `gpt-6.1-terra`; every engine ticket
  names `sonnet-5.5` or `gpt-6.2-sol`, so no engine ticket can start.
- On a Claude harness, `step` refused 3612 (`opus-5.5 / gpt-6.2-sol`)
  for its OpenAI word, though its Claude word is known: `harness::launch`
  errs on a word the matrix doesn't know "whichever member it is", while
  a known word with no argument for the harness only makes that member
  unavailable (the roles' rule).
- `harness launch --model "sonnet-5 / ..."` maps to `claude-sonnet-5`,
  so even a hand-edited pair launches Sonnet 5, not the Sonnet 5.5 the
  tickets mean: the word was right, the list was missing the new one.

The conductor worked around all of it by hand for every worker
(worktree, `journal start`, a brief rebuilt from `harness launch`).

Nick, 2026-12-21, of the six problem groups the run found: "All six
block". This is the first; it blocks 0.3.0 (0073). It is a fix
(0164's `fix` kind, which alone would wait for 0.3.1), made a 0.3.0
blocker by Nick's word.

The class (`AGENTS.md` rule 14): a model word a project's ticket writes
that Shuyi Crew's matrix doesn't know. Shuyi Crew reads no project's
ticket (rule 4), so the guard can't list the engine's words; it fixes
both halves instead: the words current on 2026-12-21 are in the
matrix, and an unknown word stops only the member the harness would
run, never a pair whose runnable member maps.

Builds on 3708 (the matrix and its model words). A model override for
`step` or `course` (the record's "harnesses.ron is compiled in" item)
is a feature for a later minor release, not this.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/tests/conduct.rs`, `CHANGELOG.md`

**In:**
- **The words.** `harnesses.ron` gains `sonnet-5.5` (family `claude`,
  its `claude-code` argument checked on the day from the `claude-api`
  skill's model table, with the date and source, as the other rows) and
  `gpt-6.2-sol` (family `openai`, no Codex argument checked, as
  `gpt-6.1-sol`). Any other word current in that table on the day the
  worker runs goes in too, with its source.
- **A pair needs only the half its harness runs.** In `harness::launch`
  an unknown word is unavailable, as a known word with no argument for
  the harness already is: the role takes the other member. Only when
  neither member maps is it an error, and that error names each unknown
  word, the ticket and the known words, as today.
- **What `step` says.** A launch whose other member was unknown carries
  one note naming the word, so a typo is seen, never a refusal.

**Out (do not do):**
- A project, user or conductor override of the model list, or loading
  `harnesses.ron` from outside the binary: a feature, later.
- Codex arguments for OpenAI words: no row was checked.
- Reading a project's tickets for their words (`AGENTS.md` rule 4).

## Implementation steps

1. The guard's tests, failing on today's `main`.
2. The two words in `harnesses.ron`, checked on the day.
3. `launch`'s rule for an unknown member, and the note.

## Acceptance criteria

- [ ] `harness launch --harness claude-code` on `sonnet-5.5 /
      gpt-6.2-sol` and on `opus-5.5 / gpt-6.2-sol` gives the Claude
      word's checked argument (`claude-sonnet-5-5` and `claude-opus-5-5`
      if the table on the day says so); on today's `main` both fail.
- [ ] A pair whose OpenAI word is unknown launches on `claude-code`
      from its Claude word, with a note naming the unknown word (a test).
- [ ] A pair whose Claude word is unknown, on `claude-code`, is refused
      naming that word, the ticket and the known words (a test).
- [ ] `step` in a course on a temp project whose fake `items` lists a
      ticket with `sonnet-5.5 / gpt-6.2-sol` launches it on
      `claude-code` (`tests/conduct.rs`): the regression test for the
      record's refusal, named on the completion notes' `Guard:` line.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `harness.rs` unit tests: the engine's two pairs of 2026-12-21; an
  unknown OpenAI member; an unknown Claude member.
- `tests/conduct.rs`: `step` launches a ticket with `sonnet-5.5 /
  gpt-6.2-sol` on `claude-code`.

**Estimated size:** small, under 150 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
