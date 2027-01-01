---
id: "0250"
title: "A reserved id can be handed to another branch: a ticket written on one branch and carried by another's pull request fails the ids guard, and no command moves the reservation"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0250 — A reservation moves to another branch

## Context

On 2026-12-27, 0248 and 0249 were written on the local branch
`ticket-0236-holders-seen-again`, and 0245 on
`ticket-finished-course-is-over`. Both branches were merged into 0248's
own, whose pull request #221 then failed the `tickets` check: each id is
reserved for the branch it was written on, and the guard (0032, 0034)
asks for the head of the pull request that adds it.

Nothing moves a reservation. `cargo xtask next-id reserve ticket 0245`
from the new branch is refused, `--for` only names the owner of an id
that is free, and the refusal says to take a new id, which is wrong for a
ticket the journal and a release already name. What was left was a
second pull request that only adds the ticket files, and a merge more
for Nick.

The code is Shuyi Crew's (`shuyi-crew id reserve`,
[`docs/ids.md`](../../docs/ids.md)); `cargo xtask next-id` calls it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ids.rs`, `crates/shuyi-crew/src/id.rs`, `crates/shuyi-crew/tests/ids.rs`, `xtask/src/ids.rs`, `xtask/src/main.rs`, `docs/ids.md`, `tickets/README.md`, `changelog/0250.md`

**In:**
- **`id reserve <kind> <number> --from <owner>/<repo>:<branch>`** moves
  the reservation the named head holds to this branch, or to the head
  `--for` names. `cargo xtask next-id reserve ticket NNNN` takes the
  same flag.
- **One update, never a delete.** The ref goes to a new commit naming the
  new owner, leased on the commit that was read, so the id is never free
  in between and a race loses rather than overwrites.
- **Refused, changing nothing,** each with who holds it: the holder isn't
  the head `--from` names; an open change of the old head adds the id;
  the id is on `main`. Where the open changes can't be read, it is
  refused too, as nothing shows the old head gave the id up.
- **The refusals that send people here** (`id reserve`'s and the guard's
  "it is another change's id") name this command beside a new id.
- `docs/ids.md` and `tickets/README.md`, *Numbering*, say it.

**Out (do not do):**
- Moving a reservation by itself, from a merge or a branch's history: the
  one who carries the ticket says so.
- Freeing an id: one reserved and never used stays reserved.

## Implementation steps

1. The move in `ids.rs`, through `Origin`, with its re-check as a
   same-owner confirmation has.
2. The flag in `id.rs` and in `xtask`.
3. The refusals' words, then the docs.

## Acceptance criteria

- [ ] An id reserved for one branch, moved with `--from` from another,
      passes the guard for the second and fails it for the first.
- [ ] A wrong `--from`, an open change of the old head that adds the id,
      an id on `main` and unreadable open changes are each refused, the
      ref left as it was.
- [ ] A ref that changed after it was read isn't overwritten.
- [ ] The guard's and `id reserve`'s refusals name the command.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit, in `ids.rs` with `FakeOrigin`: the move, each refusal, the lost
  race.
- Integration, in `crates/shuyi-crew/tests/ids.rs`: the move between two
  branches with the built program, then `id check` for each head.

## Completion notes

*(Filled in by the session that completes the ticket.)*
