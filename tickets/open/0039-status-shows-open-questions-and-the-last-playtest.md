---
id: "0039"
title: "`status` shows the open questions and the last playtest, once a store holds them"
type: feature
milestone: "Engine: studio"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["3710", "3714"]
nick_input: none
completed:
---

# 0039 — `status` shows the open questions and the last playtest, once a store holds them

## Context

3705 built `shuyi-crew status` (`docs/status.md`), whose answer ADR-0187
§4 says holds "the last failing checks and playtest, open questions".
When 3705 landed, no store held a question or a playtest, so its answer
carries `playtest: null` and `questions: []`, and its schema
(`crates/shuyi-crew/schemas/status.v1.json`) allows nothing else. No open
ticket adds them: 3710 writes `design/questions/Q-NNNN.ron`, and 3714
plays an item through `playtest`, but neither names `status`.

**Either order with 0045:** if 0045 is done, its pane snapshot's
`questions` count also counts the blocking questions `status` shows
here; if not, nothing to do (0045 counts them).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/src/questions.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `docs/status.md`, `crates/shuyi-crew/tests/status.rs`

**In:**
- `status`'s `questions`: each open question 3710 stores (its id as a
  ref, its class, what waits on it), in the order the store gives, after
  the failing checks; blocking ones first.
- `status`'s `playtest`: the last playtest 3714 records (its item, its
  band, pass or fail, a ref to its result), or null when none.
- Both in the budget's cut order (`shuyi-crew-plan`'s `status::fit`):
  questions that don't block are cut after the held rows, the playtest
  never; `limits.cut` says where the whole is.
- The schema and `docs/status.md`; the next action asks a blocking
  question's answer before it starts a worker.

**Out (do not do):**
- The questions' routing and asking: 3712. The playtest itself: 3714.

## Implementation steps

1. Read the questions and the last playtest where 3710 and 3714 keep
   them, through what those tickets give (never a project's own files,
   `AGENTS.md` rule 4).
2. Add them to `StatusInput`, the rows, the cut order and the text.
3. The schema, the docs, the tests.

## Acceptance criteria

- [ ] A fixture with two open questions, one blocking, shows both in
      `status`, the blocking one first, and the next action names it.
- [ ] A fixture with a failed playtest shows it in `status` with its ref.
- [ ] The cut order's unit test covers the questions.
- [ ] `status --json` validates against the schema.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the cut order with questions; the next action with a blocking
  question.
- Integration: `status` on fixtures with questions and a playtest.

## Completion notes
