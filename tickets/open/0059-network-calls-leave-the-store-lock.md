---
id: "0059"
title: "Network calls leave the store's lock: a claim pushes its refs without holding the clone-wide lock, and two sessions still never claim one resource"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0059 — Network calls leave the store's lock

## Context

Ticket 0024 put every network git call under a deadline and bounded the
wait for the store's lock, naming its holder. It left the calls where
they were: `claim()` (`crates/shuyi-crew/src/claim.rs`) takes the
clone-wide store lock, then pushes each exclusive resource's ref
(`push_refs`, `repush`), reads `origin` (`refs::listed`, `refs::holder`'s
fetch), and the sweep's `release` deletes refs, all under the lock. So a
slow `origin` still holds every other writer and reader of the clone
(`journal`, `claim`, `watch`, `plan`'s read of the live runs) for up to
two network deadlines (`deadlines.network_git_secs`, 60 s by default),
and they give up after `deadlines.lock_wait_secs` (120 s) with an error
naming the claim's process. 0024's *Out* names this ticket.

The lock is what keeps two sessions of one clone from claiming one
resource at once: the claim reads `claims.ron`, finds it free, and
writes its claim, all under the lock. Moving the network calls out must
keep that local race closed.

## Nick input

None.

## Scope

**In:**
- **A claim in two phases.** Under the lock, a claim checks the local
  claims, refuses what another run holds, and records its wanted
  exclusive resources as pending for its branch (in `claims.ron`, so a
  concurrent claim of the same resource in this clone is refused, naming
  the pending holder). It lets go of the lock, pushes the refs, then takes
  the lock again to make the pending claims held (pushed or local only,
  as today) or to remove them (lost to another clone, or a push that
  timed out: the claim is refused, as 0024 has it).
- **A pending claim that is never finished** (its process died between
  the phases) is let go of by the sweep once its process is gone (the
  claim records the pid and start time, as `land`'s lock record does);
  until then it holds, as a claim does.
- **The sweep's releases** delete their refs outside the lock the same
  way: the claims to release are marked under the lock, deleted on
  `origin` without it, and removed under it.
- `docs/live-state.md` says what the lock covers, and that the network
  calls run outside it.

**Out (do not do):**
- `land`'s network calls and the land lock (`refs/shuyi-crew/land`,
  `land.lock`): 3704's and 3708's.
- `id`'s reservations (`refs/shuyi-crew/ids/`), which take no store lock.
- Changing the deadlines or the lock's bound (0024's).

## Implementation steps

1. A pending state on a claim in `claims.ron`, with its holder's pid and
   start time; `CLAIMS_VERSION` raised if the format changes, and an
   older file read.
2. `claim()` split into its two phases around the pushes.
3. The sweep's and `release`'s deletes outside the lock.
4. Docs.

## Acceptance criteria

- [ ] While a claim's push to an `origin` that never answers is in
      flight (0024's stalled `git://` origin), a `journal` call in
      another worktree of the clone succeeds at once.
- [ ] Two `claim --staged` of one exclusive resource, started together
      in two worktrees of one clone with a slow `origin`, end with one
      claim held and the other refused naming its holder, over 20 runs.
- [ ] A claim whose process is killed between its phases leaves a
      pending claim that holds until the sweep sees the process gone,
      then is let go of with a `release` event.
- [ ] A push that times out still refuses the claim and leaves no claim,
      pending or held.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Integration: the stalled `origin` with a concurrent `journal`; the
  race of two claims; a claim killed between its phases.
- Unit: the pending claim's record and its reading by an older-format
  file.

## Completion notes
