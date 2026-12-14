---
id: "0038"
title: "A failed landing that took over its own pushed lock says whether the earlier push's record was put back"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0038 — A failed adopted landing says whether its restore held

## Context

A landing by pull request can take over its own earlier pushed lock
(`LockVerdict::Adopt`): `Lander::try_ref` swaps `refs/shuyi-crew/land` from
the earlier push's record to one naming this landing as the adopter, and
keeps that record in `Lander::adopted`. If this landing then fails before
its push, `Lander::fail` puts the earlier record back:

```rust
if let Some(adopted) = &self.adopted {
    let _ = refs::replace(self.root, LAND_REF, &commit, adopted);
}
```

The result is discarded, and the message says "the land lock is kept until
its pull request merges or closes" whether or not the restore happened. If
`origin` can't be reached (the same failure that may have failed the
step), the ref stays at this landing's adopting record after it has
exited. Other landers then see a takeover by a process that is gone,
not the earlier push's record.

The weakness predates ticket 0036. CodeRabbit's review of PR #23 noted
that 0036 makes it easier to hit: the publish-time re-read of
reservations reads `origin`, so a remote failure there fails an adopted
landing after the takeover and before any push.

## Nick input

None.

## Scope

**In:**
- `Lander::fail` reads the outcome of putting the earlier record back. On
  success it says the earlier push's record holds the lock, as now. If it
  can't confirm it, it re-reads `LAND_REF` (as `push` does after a
  failure that may have gone through): at the earlier record, it says the
  restore held; otherwise it says the lock may still name this landing
  as adopter and gives the command that puts it back (the ref, the
  commit it is at, the earlier record's commit).
- A test with a bare `origin`: an adopted landing fails before its push
  while the restore can't reach `origin` (for example, its URL switched
  to a missing path by a check command), and the message names the
  recovery; with `origin` reachable, the earlier record is back.

**Out (do not do):**
- How a lander reads an adopter that is gone (the stale-lock rule):
  unchanged.
- Ticket 0036's publish-time re-check itself.

## Implementation steps

1. Make the restore's result part of `fail`'s message, with a re-read of
   `LAND_REF` when the swap reports an error.
2. The test, then `docs/land.md` (*A failure*).

## Acceptance criteria

- [ ] A failed adopted landing whose restore succeeded says that the
      earlier push's record holds the lock, and `LAND_REF` is at it.
- [ ] One whose restore failed, and the ref isn't back, says so and gives
      the command that puts it back.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- `crates/shuyi-crew/tests/land.rs`: the two cases above.

## Completion notes

*(Filled in by the session that completes the ticket.)*
