---
id: "0062"
title: "A call that timed out exits 1, never with the refusal code"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0062 — A call that timed out exits 1, never with the refusal code

## Context

Ticket 0024 times out a call that never returns; a `claim` whose push or
read timed out fails closed, its text written by `refused_timed_out` in
`crates/shuyi-crew/src/claim.rs`, starting `refused: `. Ticket 0029 gave
a refusal its own exit code, 3, and `refusal::exit_of` reads any error
starting `refused: ` as one. The two landed side by side (#46, #49), the
CI runs of both on `main` cancelled, so on `main` a timed-out claim
exits 3, and two tests of `crates/shuyi-crew/tests/deadline.rs` fail:
`a_claim_whose_push_stalls_times_out_and_refuses_the_commit` and
`a_journal_call_while_a_stalled_claim_holds_the_lock_never_hangs`, each
wanting 1.

By 0029's own definition a refusal is a call that did nothing because
the state says no, not because something broke. A network call that
didn't answer is something broken: it exits 1, as 0024 and
`docs/live-state.md` say.

## Nick input

None.

## Scope

**In:**
- A timed-out error is never a refusal, whatever its wording: `refusal::is`
  is false for any error `deadline::is_timed_out` names, so it exits 1
  even when wrapped in refusal text.
- The timed-out claim's text (claim and repush) no longer starts
  `refused: `, and its last line names the recovery, after any notes.
- Each other 0024 timeout path checked: the sweep's release and the
  store-lock wait already don't start `refused: ` and exit 1.
- `docs/live-state.md`'s *Exit codes* says a call that timed out is an
  error.

**Out (do not do):**
- Any change to the deadlines themselves, or to what a timed-out call
  takes back.

## Implementation steps

1. `refusal::is` refuses a timed-out error.
2. The claim's timed-out text: no prefix, notes before the recovery.
3. The doc.
4. Tests.

## Acceptance criteria

- [x] Both deadline tests pass: a timed-out claim exits 1.
- [x] A timed-out error, refusal text or not, is not `refusal::is`, and
      exits 1.
- [x] The timed-out claim's last line names the recovery; the store-lock
      wait's error is not a refusal.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- A unit test in `refusal.rs`: a timed-out error, also wrapped in
  `refusal::text`, is not a refusal and exits 1.
- A unit test in `claim.rs`: the timed-out claim's text is not a
  refusal, and its last line is the recovery, after its notes.
- A unit test in `store.rs`: the lock-wait error is not a refusal.
- The two existing deadline tests.

## Completion notes

`refusal::is` is false for any error `deadline::is_timed_out` names, so a
call that timed out exits 1 whatever its text, even wrapped in
`refusal::text`. The claim's timed-out text (`claim_timed_out`, was
`refused_timed_out`) gives its notes first and the recovery, "Try again
once origin answers.", on its own last line. Ticket 0059 landed while
this was open: it also dropped the text's `refused: ` prefix and took
`repush` out, so the merge keeps 0059's code and this ticket's guard and
message shape. The sweep's timed-out release
(a warning) and the store-lock wait ("waited <n>s for the store's lock")
never started `refused: `; the lock wait now has a test saying so.
`docs/live-state.md` says a timed-out call is an error, never a refusal.

Guard: `refusal::tests::a_call_that_timed_out_is_an_error_whatever_its_text`
(a timed-out error, bare or in refusal text, exits 1),
`claim::tests::a_claim_that_timed_out_is_an_error_its_recovery_last`, the
lock-wait assertion in `store::tests`, and the two deadline tests.

Follow-ups: none.
