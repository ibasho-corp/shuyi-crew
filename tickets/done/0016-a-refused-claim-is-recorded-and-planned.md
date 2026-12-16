---
id: "0016"
title: "A refused claim is recorded: a `refused` event under the same lock, and `plan` reads it as a discovered edge from the holder's item to the refused run's, which waits"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0016 — A refused claim is recorded and planned

## Context

Found by the coordination lens of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). The user doubts that a model finds implicit
cross-dependencies between parallel tickets unaided; a claim that grows
into another run's exclusive resource mid-run is the clearest such
case, and today it leaves no trace.

`claim()` builds its refusals and returns `Err("refused: ...")` before
any append, and the journal's `Kind` has no refused or blocked
variant. So the conductor can't pause or re-order on it, the planner
gets no `Discovered` edge (the refused run should land after the
holder; `shuyi-crew-plan` has the edge type, with no writer), and the
conflict learner never counts the missed pair. 3708's journal-event
table names a `blocked_on` with no defined writer.

**Amended on 2026-12-15** after Nick's merge-order note (Nick,
2026-12-15: merge order matters for "resolving errors", not for green
features): 0052 keeps an order only where a failure or a resource
clash is behind it. A refused claim is a clash on an exclusive
resource (one writer at a time), so its edge stays, and now says so:
it carries the cause `resource`, naming the resource, and its why
names the holder of that resource.

**Either order with 0052:** if 0052 is done, the edge is built with
its `Cause::Resource { resource }` (a discovered edge has no other way
to be built then); if not, 0052 gives this edge that cause.

## Nick input

None.

## Scope

**In:**
- A refused `claim` writes one `refused { resources, holder_branch,
  holder_item }` event per blocking holder, under the same lock,
  claiming nothing: B refused on X held by A and on Y held by C writes
  two events. A second refusal on the same pair and resource writes no
  new event while the first is open; each event closes when its holder
  releases or lands, or, for a holder in another clone, when its ref is
  gone from origin.
- `holder_item` is the item of the holder's open start in this
  clone's journal. A holder in another clone has none here (the journal
  is per clone, and its ref names a branch): the claim ref's commit
  gains an `Item: <id>` line when its run has an open start, and
  `holder_item` is read from it. When neither gives an item (a ref an
  older version wrote, a run with no start) `holder_item` is absent: the
  event is still written, and `plan` writes no edge for it but names
  the holder branch in the refused item's reason.
- `plan` reads an open `refused` as a `Discovered` edge from the
  holder's item to the refused run's item (`from` goes first, `to`
  waits), with code `discovered`, its cause the resource (0052's
  `Cause::Resource`, where done) and its why `<B> waits: <resource>
  held exclusively by <A>`. With two resources held by one holder, one
  edge, its why naming both.
- The refusal message names the edge written.
- A refusal keeps its rollback's warnings. When another clone's ref
  refuses B after B pushed a ref for X in the same call, and the
  rollback can't delete X's ref, `claim` today drops that warning with
  the refusal (`push_refs` puts it in `notes`, and the `Err` returns
  without them), so X stays on origin unseen. The refusal message
  names each ref left on origin and how it goes: the ref names B's
  branch, so B's next claim of X adopts it as its own claim
  (`push_refs`'s same-branch case) and B's release deletes it. If B
  never claims X again, the ref outlives B: B's release frees only what
  this clone stored, and `release --holder <B's branch>` deletes it;
  once 0015 is done, that release meets its rule for a branch with refs
  on origin and no claim here, so only the user's forced release
  deletes it. The refusal says the ref then needs the user's release
  of B's branch, without naming `--force` (0015 keeps it out of the
  hook's refusal).
- `docs/live-state.md` and the journal schema (a minor version) gain
  the event. **Either order with 3708:** if 3708 is done, its
  journal-event table's `blocked_on` is this event; if not, 3708 uses
  it. **Either order with 3730:** if 3730 is done, its addressing sends
  the event to the holder's run; if not, 3730 adds it.

**Out (do not do):**
- The refusal's wording otherwise: 0015.
- Retrying a failed rollback delete on its own, or keeping the
  leftover ref as a claim of the refused run: the refusal names it,
  and the paths above clear it. A documented limit.
- Deleting a leftover ref of a run that is over without the user's
  forced release (0015): a documented limit.

## Implementation steps

A suggested plan.

1. The event in `store.rs` and the schema.
2. The append in `claim()`, under the lock it holds.
3. The edge in `plan`'s inputs.

## Acceptance criteria

- [x] Two worktrees, B refused on A's exclusive resource: the journal has
      one `refused`; `plan --json` shows the edge from A's item to B's
      (B waits) with code `discovered`, its why naming the resource
      (and, with 0052 done, its cause `resource`); a second refusal on
      the same pair writes no new event.
- [x] After A releases, the edge is gone from `plan`.
- [x] B refused on X held by A and on Y held by C: two `refused`
      events and two edges, A to B and C to B; after A releases, only
      C to B remains, and after C releases, none.
- [x] Two clones and a bare remote, B refused by A's ref on origin:
      the `refused` event's `holder_item` is A's item, read from the
      ref; with a ref that has no `Item:` line it is absent, `plan`
      shows no edge and names A's branch in B's reason.
- [x] Two clones and a bare remote whose hook refuses deleting B's
      ref for X: B, refused on Y, gets a refusal that names X's ref
      left on origin. With the hook then removed, B's next claim of X
      takes that ref as its claim, and B's release deletes it from
      origin. The refusal contains no `--force`.
- [x] The same, but B never claims X again and ends: with 0015 done,
      `release --holder <B's branch>` keeps X's ref and says its
      liveness can't be read here, and the forced release, with
      `--why`, deletes it; without 0015, the plain release deletes it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the edge and its direction from a fixture journal; two holders;
  an absent `holder_item`; the dedup of a second refusal.
- Integration: two worktrees and a bare remote; two clones and a bare
  remote, for a holder in another clone, and with a remote hook that
  refuses the rollback's delete.

## Completion notes

A refused `claim` journals one `refused { resources, holder_branch,
holder_item, refs }` event per blocking holder, under the lock it holds,
claiming nothing; a second refusal on the same pair and resources (and,
for another clone, the same ref at the same commit) writes nothing and
names the open event. An event is open until a `release` of its holder,
the close of the holder's open start of the time, or, in another clone,
until none of its refs points at its commit on origin
(`store::open_refusals`, then `plan`'s ref check). A claim ref's commit
carries `Item: <id>` when its run has an open start
(`refs::claim_of`). `plan` reads each open refusal as a `Discovered`
edge from the holder's item to the refused run's item, code
`discovered` (`wave::refusals`); the refusal message names the event
and the edge, or why there is none. The rollback's leftover refs are
named in the refusal with how they go, and every warning of the call is
kept. `docs/live-state.md`, the journal schema (a new kind, still
`v: 1`, as the versions rule asks), the conduct skill's journal-event
table (3708 is done: its `blocked_on` is this event), and `watch
--until-event` (it acts on `refused`) gain it.

**Deviations:**
- *Ends the graph doesn't list.* A project's `items` lists ready items,
  so the two runs' items are often not in the graph. An end that runs is
  added as an item of its own, never planned (it runs), so the edge is
  drawn. A holder in another clone with a known item becomes a live run
  of `plan`'s that takes no slot and holds the refused resources
  exclusively, so the edge has a start and nothing else is planned onto
  them.
- *A holder with no item.* "Names the holder branch in the refused
  item's reason" needed a reason with no edge: the planner's `Params`
  gains `blocked_on_branch` (code `discovered`, "blocked on branch `a`
  (its item unknown here)"), with a golden case. The same reason covers
  a holder item that is neither listed nor running, and a holder of the
  refused run's own item, where an edge would be a cycle or plan an
  unlisted item.
- *When the refused item shows a reason.* As with a blocking problem, a
  running item is never held: the edge is in `plan`'s edges while it
  runs, and once its session ends (`ended-unfinished`) its item is held
  by it, its claims kept a holder's.
- *The amendment of 2026-12-15* (merged from `main` while this PR was
  open): the edge's why is `<B> waits: <resources> held exclusively by
  <A>`, one edge a pair naming every resource. The planner's
  `Discovered` gains an optional `why` for it (a golden case). 0052 is
  open, so it gives this edge its `Cause::Resource`, as the amendment's
  "either order" says.
- *0059 landed while this PR was open* (a claim's network calls run
  outside the store's lock). A refusal by a holder in this clone is
  journaled in the claim's first step under the lock; one by another
  clone's ref, in its last step under the lock again, with the refs its
  rollback left. The run's item rides with the refs to push.
- The event keeps `refs` (each ref and its commit) beside the ticket's
  three fields, so a closed other-clone holder is told from a new one.
- *0015 landed while this PR was open.* Its `Held` refusal lines carry
  the holder's item and ref here, and its refusal text is followed by
  what was journaled, the refs left on origin and the call's notes. The
  acceptance's "with 0015 done" branch is the one tested: `release
  --holder <B's branch>` keeps the ref, saying its liveness can't be read
  here, and the forced release with `--why` deletes it.

Follow-ups: none.
