---
id: "0063"
title: "A claim whose network call times out exits 1, an error, not 3"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0063 — A claim whose network call times out exits 1, an error, not 3

## Context

Ticket 0024 made a claim whose push, read or fetch times out fail
closed, and wrote its text by hand starting `refused: `
(`refused_timed_out` in `crates/shuyi-crew/src/claim.rs`). Ticket 0029,
landed next, made that prefix mean a refusal: `refusal::exit_of` exits
3 for any text that starts with it. So a timed-out claim now exits 3,
while `docs/live-state.md` says "it is refused (exit 1)": whether
`origin` holds the ref is unknown, which is broken, not "the state says
no". Its last line isn't a recovery either: the take-back warnings come
after it.

`main` is red since: `tests/deadline.rs`'s
`a_claim_whose_push_stalls_times_out_and_refuses_the_commit` and
`a_journal_call_while_a_stalled_claim_holds_the_lock_never_hangs`
expect 1 and get 3. Both PRs' CI runs were cancelled, so it went
unseen; found by 0061's verification.

## Nick input

None.

## Scope

**In:**
- A timed-out claim's text no longer starts with `refusal::PREFIX`, so
  it exits 1; it still says the claim and the commit are refused.
- A guard: no string in `crates/*/src/` but `refusal.rs` spells the
  prefix by hand, so a refusal's text comes only from `refusal::text`
  (a unit test or a `cargo xtask` check).

**Out (do not do):**
- Making a timeout a refusal (exit 3): the doc's exit 1 stands.
- 0059's lock work.

## Implementation steps

1. Drop the hand-written prefix from `refused_timed_out`.
2. The guard over every source file.
3. Run `tests/deadline.rs`.

## Acceptance criteria

- [ ] A claim whose push times out exits 1, claims nothing, and refuses
      the commit; `tests/deadline.rs` passes.
- [ ] A hand-written `"refused: "` in a source file outside `refusal.rs`
      fails the guard.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- `tests/deadline.rs`'s two stalled-claim tests, as they are.
- The guard's own test.

## Completion notes
