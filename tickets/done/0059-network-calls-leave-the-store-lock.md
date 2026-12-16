---
id: "0059"
title: "Network calls leave the store's lock: a claim pushes its refs without holding the clone-wide lock, and two sessions still never claim one resource"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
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

- [x] While a claim's push to an `origin` that never answers is in
      flight (0024's stalled `git://` origin), a `journal` call in
      another worktree of the clone succeeds at once.
- [x] Two `claim --staged` of one exclusive resource, started together
      in two worktrees of one clone with a slow `origin`, end with one
      claim held and the other refused naming its holder, over 20 runs.
- [x] A claim whose process is killed between its phases leaves a
      pending claim that holds until the sweep sees the process gone,
      then is let go of with a `release` event.
- [x] A push that times out still refuses the claim and leaves no claim,
      pending or held.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Integration: the stalled `origin` with a concurrent `journal`; the
  race of two claims; a claim killed between its phases.
- Unit: the pending claim's record and its reading by an older-format
  file.

## Completion notes

The store's lock now covers only local work: `claims.ron`, the journal,
and the liveness probes. No network call runs under it.

- **The record.** `Claim` gains `pending: Option<Pending>` (`op`
  `Claim` or `Release`, `pid`, `started`), absent in an older file
  (`#[serde(default)]`). `CLAIMS_VERSION` is 2; the reader takes 1 and
  2. A file with no pending claim is written as version 1, so a build
  from before this ticket in another worktree still reads it in every
  moment but a claim's push or a release's delete; while one is
  pending it refuses the file by its version, instead of reading a
  pending claim as held. `process.rs` (new) holds `started` and `alive`,
  moved from `land.rs` unchanged, which both now use.
- **`claim()`** takes the `Store`: the sweep (which takes the lock
  itself), then step 1 under the lock (refusals, and each new resource
  written pending, its ref's commit made), the pushes without it, and
  step 3 under it (held and the `claim` event, or removed and refused).
  A pending claim of another run refuses with its own wording
  (`How::Pending`, "is being claimed by branch `a` …, its push to origin
  in flight"). A claim that pushes nothing stays one step.
- **Releases** (`release`, `release --holder`, the sweep) are three
  steps too: mark pending release, delete without the lock, remove and
  journal, or restore each claim's earlier state when a delete timed
  out (0024's "nothing is released"). `release --holder` reads `origin`'s
  refs with no lock held. `watch`'s pass sweeps before it takes the lock
  for its merges.
- **The sweep** lets go of a live run's pending claims whose process is
  gone (a `release` event, `why` naming the pid), and a gone run's
  `outcome-unknown`s are journaled in the last step, only once it holds
  no claim, so two sweeps at once never close its starts twice.

Deviations, each needed to keep the local race closed:
- Every new resource is written pending, not only the exclusive ones
  the ticket names: a non-exclusive claim written only in step 3 could
  hold a resource beside an exclusive claim that was pending meanwhile.
- A claim of a resource pending for its **own** holder in another
  process (a sub-agent and its parent, ticket 3708) waits for it, at
  most `lock_wait_secs`, instead of counting it as held: that claim may
  still lose to another clone.
- A release keeps (with a warning) a claim another live process is
  claiming or releasing, instead of taking it from under that process;
  a gone run with such a claim is kept until the next sweep.
- A `repush` that timed out now also takes back the new refs the same
  claim had pushed; before, they stayed on `origin` with no claim.
- Merged with tickets 0017 and 0029, which landed meanwhile: the sweep's
  clearing of a gone run's conflicts runs in its release's last step,
  once the run holds no claim; the new refusals go through
  `refusal::text` (exit 3). A claim whose push timed out exits 1 again,
  as 0024's test and `docs/live-state.md` say: its text no longer starts
  `refused: `, which 0029 had turned into exit 3 although a timeout is
  `origin` broken, not the state saying no.

Tests: `deadline.rs`'s stalled-lock test now checks the ticket's
outcome (the journal succeeds at once, and `b`'s claim is refused
naming `a`'s pending claim); the bounded wait naming its holder is
kept, with the test holding the lock itself. New: the race of two
claims over 20 runs against an `origin` whose `pre-receive` hook
sleeps, and a claim stopped between its steps, let go of by `watch
--once` once it is gone. Unit tests: the pending record's round trip
and version, a version-1 file read and a version-3 one refused, and the
pending refusal's line and `held_elsewhere` cases.
`docs/live-state.md` says what the lock covers and adds *Pending
claims*; `docs/shuyi-crew-ron.md`'s `lock_wait_secs` row says the
bound's reason changed, its value not.

Follow-ups: none.
