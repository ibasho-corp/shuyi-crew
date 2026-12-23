---
id: "0176"
title: "A detached landing charges its read id once"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0176 — A detached landing charges its read id once

## Context

**Ready on landing:** it fixes code 0142 adds, and needs nothing else.

0142's `land <item> --detach --ack R<n>` charges one use of the read id
when it accepts the call, then starts a supervisor that runs `land
<item> --ack R<n>` again, which charges a second use. With one use left,
or with a project's `read_id_uses: Some(1)`, the detached call says it
started while its landing is refused at the charter gate. The
supervisor's `detached-finish` then records exit 3, which the conductor
reads as queued or held. Found by CodeRabbit on 0142's PR (#132),
`main.rs` where the supervisor's arguments are built.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/tests/unattended.rs`

**In:**
- One use of the read id per detached landing: the call that accepts
  `--detach` charges it, and the supervised `land` runs on that
  acceptance without charging again.
- The hand-over can't be used to skip the gate. A `land` started from a
  shell, without the supervisor's own record of the accepted call, still
  charges its read id as before.

**Out (do not do):**
- Who owns a detached result (0175).

## Implementation steps

1. Have the accepting call write a one-time token beside the detached
   step's log, naming the start event and the read id. The supervisor
   passes the token's path to its child, which checks it against the
   journal's `detached-start`, deletes it, and skips the charge.
2. A token that doesn't match, or is used twice, is refused.

## Acceptance criteria

- [x] With `read_id_uses: Some(1)`, a fresh read lands detached: one
      use charged, the landing runs.
- [x] A `land` run by hand with a used-up read id is refused, as before.
- [x] A token that is reused or doesn't match is refused.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: a one-use read landing detached; a replayed token.

**Estimated size:** small.

## Completion notes

`land <item> --detach` charges its read id, then writes a token beside
the step's log (the `detached-start` and the read id). The supervisor
runs `shuyi-crew detached-land <detached-start> land <item> --ack R<n>`,
which takes the token under the store lock in place of a second charge.

Not what a reader would expect:

- The child is given the `detached-start`, not the token's path: the
  path follows from the step's log in the journal. It is an argument,
  not an environment variable, so no `shuyi-crew` the landing's own
  checks run inherits it.
- A refused token exits 1, not a refusal's 3: a `detached-finish` with
  exit 3 reads as queued, which is the confusion this ticket names.
- The accepted landing doesn't read the charter again, so a compaction
  between the call and its landing no longer refuses it.
- `charter.rs` didn't change: the gate moved out of `main` into
  `pass_gate`. The landing test is in `tests/land.rs`, where a fixture
  really lands.

Coordinated: told 0135, 0145, 0191 and 0198 before the first edit.
Coordinated: 0191 and 0198 (`CHANGELOG.md`; with 0198 also
`docs/land.md` and `tests/land.rs`, other sections: no shared piece, no
landing order).

Guard: `a_one_use_read_id_lands_detached_and_is_then_used_up`
(`tests/land.rs`) and
`a_detached_landings_token_passes_its_own_landing_once`
(`tests/unattended.rs`).

Follow-ups: none.
