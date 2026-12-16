---
id: "0061"
title: "A refused problem or resolve exits with the refusal code, its last line the recovery"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0061 — A refused problem or resolve exits with the refusal code

## Context

Ticket 0029 gave a refusal its own exit code, 3, apart from an error's 1
and bad usage's 2 (`crates/shuyi-crew/src/refusal.rs`,
`docs/live-state.md`'s *Exit codes*). The refused `claim`, `release`,
`journal start`, `journal finish` and `--ack` now exit 3, each ending on
its recovery. `land`'s holds come with 0031 and 0052.

`problem` still refuses with exit 1 (`crates/shuyi-crew/src/problem.rs`):
a problem written from another item's run (`branch <b> runs <item>`)
and a `--resolve` refused while its `--ref` question has no answer. An
agent reads those as broken.

## Nick input

None.

## Scope

**In:**
- `problem`'s refusals are written with `refusal::text`, so they exit 3.
  Each one's last line names the recovery: report from the item's own
  run (or the conductor), or answer the question first.
- `problem`'s help line and `docs/live-state.md`'s list of refusals name
  them.

**Out (do not do):**
- `land`'s refusals (0031, 0052).
- A text over the limit, or a bad `--kind`: those stay errors or bad
  usage.

## Implementation steps

1. Wrap the two refusals in `refusal::text`, recovery on the last line.
2. The help and the doc.
3. Tests.

## Acceptance criteria

- [x] A problem from another item's run, and a resolve whose question
      has no answer, exit 3, and their last line names the recovery.
- [x] A broken journal still exits 1.
- [ ] ~~`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.~~ (not done: all pass but `cargo nextest`, whose two `tests/deadline.rs` stalled-claim tests fail on `main` too; fixed by 0062)

## Tests required

- Integration (`tests/status.rs`): the two refusals' exit code and last
  line.

## Completion notes

`problem`'s two refusals (a problem from another item's run, a resolve
whose `--ref` question has no answer) are written with `refusal::text`,
so they exit 3, each ending on its recovery line: "Report it from
`<item>`'s own run, or tell the conductor." and "Answer Q-… first".
The help names exit 3 for both, and `docs/live-state.md` lists them
among the refusals. `tests/status.rs` checks both refusals' code and
last line (a `refused_with` helper, which also keeps clippy's
line-count lint), and that a broken journal still exits 1.

Verification found `main` red: 0024's timed-out claim writes a literal
`refused: ` prefix, which 0029 now reads as a refusal (exit 3, where the
doc and `tests/deadline.rs` say 1). Out of this ticket's scope, so
ticket 0062 (PR 53) fixes it; 477 of 479 tests pass here, the two failures
being those.

Follow-ups: 0067 (`write-ticket` searches the work in flight) and 0068 (CI on `main` never cancels a run), found when this ticket's session ticketed 0062's bug a second time (as 0063, dropped). main's timeout fix itself is 0062.
