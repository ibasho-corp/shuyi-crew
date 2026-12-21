---
id: "0180"
title: "`step` starts an engine ticket: the model list knows today's words, and a pair needs only the half its harness runs"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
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

- [x] `harness launch --harness claude-code` on `sonnet-5.5 /
      gpt-6.2-sol` and on `opus-5.5 / gpt-6.2-sol` gives the Claude
      word's checked argument (`claude-sonnet-5-5` and `claude-opus-5-5`
      if the table on the day says so); on today's `main` both fail.
- [x] A pair whose OpenAI word is unknown launches on `claude-code`
      from its Claude word, with a note naming the unknown word (a test).
- [x] A pair whose Claude word is unknown, on `claude-code`, is refused
      naming that word, the ticket and the known words (a test).
- [x] `step` in a course on a temp project whose fake `items` lists a
      ticket with `sonnet-5.5 / gpt-6.2-sol` launches it on
      `claude-code` (`tests/conduct.rs`): the regression test for the
      record's refusal, named on the completion notes' `Guard:` line.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `harness.rs` unit tests: the engine's two pairs of 2026-12-21; an
  unknown OpenAI member; an unknown Claude member.
- `tests/conduct.rs`: `step` launches a ticket with `sonnet-5.5 /
  gpt-6.2-sol` on `claude-code`.

**Estimated size:** small, under 150 lines, most of them tests.

## Completion notes

`harnesses.ron` gains `sonnet-5.5` (`claude-sonnet-5-5`), `haiku-5.5`
(`claude-haiku-5-5`) and `fable-5.2` (`claude-fable-5-2`), each
checked 2026-12-21 against the `claude-api` skill's model table (cached
2026-11-03), and `gpt-6.2-sol` with no Codex argument. Of that table's
other rows, only the current model of each line went in; the Mythos
models (verified organizations only) and the older generations did not.
`harness::launch` treats a word the matrix doesn't know as unavailable,
like a known word with no argument there: the role takes the other
member, and the launch carries a `note` naming the word. Only a pair
with neither member mapped is refused, naming each unknown word, the
ticket and the known words. `step` says the note once in its answer's
`notes` (a `LaunchRow` field that isn't serialized, so `step.v1.json`
is unchanged). Outside the `Touches:` line: `src/step.rs` (the note
into `notes`) and `src/harness_cmd.rs` (the `harness launch` help).
The `conduct.rs` tests sit in one module of their own, with their own
fixture helpers, as the file is shared with 0175.

Follow-ups: none

Guard: `tests/conduct.rs`'s `a_step_starts_the_half_its_harness_runs`
(`step` in a course starts `sonnet-5.5 / gpt-6.2-sol` and `opus-5.5 /
gpt-6.2-sol` on Claude Code, and a pair whose OpenAI word is unknown
with one note), both failing on the `main` before this fix, and
`harness.rs`'s `the_engines_pairs_launch_their_claude_word`,
`an_unknown_openai_word_is_passed_over_with_a_note` and
`an_unknown_claude_word_on_claude_code_is_refused_by_name`.
