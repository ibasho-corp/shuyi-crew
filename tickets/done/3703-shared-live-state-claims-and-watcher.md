---
id: "3703"
title: "shuyi-crew keeps live state in the git common directory: an append-only journal, claims that grow on first write, and a watcher that merges live branches against each other"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3701", "engine#3758"]
nick_input: none
completed: 2026-12-12
---

# 3703 — Shared live state, claims on write, and the watcher

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's answers of 2026-11-28 (`docs/decisions.md`, *the north star*),
as amended on 2026-12-02 (*the studio's layers serve the engine too,
and sessions talk while they work*), shape this ticket, and where its
text below says otherwise they win:

- **The studio is for games first, and its layers serve the engine
  too** (amended 2026-12-02). It is for every game made with Shuyi, and
  Nick tries it first on Visions of Shuyi's work; where a game's need and
  the engine's pull apart, the game's wins. The decision lists which
  layers serve the engine's own tickets.
- **Harnesses first, at tier 2.** It rides on the agent tools people
  already use (Claude Code, Codex, Cursor), through skills, MCP, and
  plugins and mods that change the harness's own UI and behaviour
  (3721). A Shuyi app of our own, Shuyi Studio (a working name), is the
  tier 3 north star (3718).
- **Four control levels:** `engineer`, `designer`, `director` (approves
  the vision at milestones, not each feel choice) and `one-shot`.
- **The floor**, at every level: money, accounts, publishing, licenses,
  and anything that leaves the machine (an upload, a push, a message).
- **Rule 1 holds per worker:** each worker works one ticket or item, one
  branch, one PR; one chat may conduct several at once, up to the
  user's agent count.
- **No token budget to ask about:** the runs use Nick's subscription.

Tickets name a third of the files they touch, so a claim made up front
misses most of a run. The study's answer (MCP Agent Mail, `turf`, with a
twist): claims grow on first write, and a write into another run's
exclusive resource is stopped. Live state must be shared by every
worktree of a clone, survive a crashed chat and never be a tracked file,
or status changes would conflict. `git rev-parse --git-common-dir` is
shared by every worktree. (The engine's playtest history, per worktree
today, moves to the engine's own git common directory in `engine#3707`,
not here.)

Its claims are Shuyi Crew's own. The engine's claims of a ticket
(`engine#3572`) stay the engine's; Shuyi Crew may read them through an
engine command later, asked of the engine as a request then.

## Nick input

None.

## Scope

**In:**
- In `crates/shuyi-crew`, `shuyi-crew journal|claim|release|watch`, storing
  under `<git common dir>/shuyi-crew/`: `journal.jsonl` (append-only, one
  event a line with an id, under a file lock), `claims.ron`. The event
  schema has a `rework` event whose required `caused_by` names the item
  or decision that made the redo necessary (written by 3712 and the
  conductor), so a grader can tell a redo another item caused from an
  item's own defect (3716).
- `shuyi-crew claim --staged`: maps the staged paths to resources and
  claims them; refuses when they write another live run's exclusive
  resource, naming the holder and `shuyi-crew release`. A claim on an
  `Exclusive` resource is also pushed as
  `refs/shuyi-crew/claims/res/<h>`, `<h>` the id's hashed name
  (ADR-0187 §1; a compare-and-swap ref helper of Shuyi Crew's own,
  which may copy the engine's `crates/cli/src/refs.rs` with a line
  saying where from), so a run in another clone is refused too; offline,
  it is local only, with a warning. This `claim --staged` takes no
  `--ack`: it is the guard before every commit, not an agent's choice
  (ADR-0187 §4).
  *(Cut on the move: the pre-commit hook in the engine's
  `scripts/git-hooks/` that ran it, since the engine never runs Shuyi
  Crew; what runs it before a commit is a hook of Shuyi Studio's mod,
  never a tracked hook of the project. The paths' resources come from a
  command the project's `shuyi-crew.ron` names, never from parsing its
  tables; the engine's half is filed as a request in the engine
  (Shuyi Engine's `AGENTS.md`, *Sibling repositories*) when this ticket needs it.)*
- `shuyi-crew watch [--every SECONDS]`: `git merge-tree --write-tree`
  for every pair of live branches and each against `origin/main`; a new
  conflict is a journal event.

**Either order with `engine#3716`:** if 3716 is done, the `rework`
event takes the shape its grader's fixture defines; if not, this
ticket defines it, and Shuyi Crew adapts it to the fixture once 3716
lands (the engine never waits on Shuyi Crew's schema).
- **Either order with 0010:** if 0010 is done, `shuyi-crew plan` fills
  the planner's `Running` from the live claims, so an item whose
  resources a live run holds is held with that run's id; if not, 0010
  does it.
- **Either order with 3739:** if 3739 is done, write the
  resource-claim and journal models in its harness (two writers, a
  crash at any step) and list their invariants in *Tests required*:
  event ids unique and rising, no half-written line read, every
  acknowledged event in the file. If not, nothing to do (3739 writes
  them).
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 67): each journal event carries
  the head commit it was written at, and when a worker's claim goes
  stale its open start is closed by an `outcome-unknown` event, so
  the history never ends on an open start.

**Out (do not do):**
- Pausing a run on a conflict: the conductor (3708) reads the event.
- Landing: 3704.
- Running an item stacked on a doubted blocker's branch: 3720.

**Estimated size:** about 1,400 lines (code 650, tests 550, docs 200).

**Split:** past 1,000 lines, split off the watcher into a new ticket.

## Implementation steps

1. The store and its lock; the journal event schema, versioned in
   Shuyi Crew's own `crates/shuyi-crew/schemas/` (never the engine's
   contract schemas).
2. `claim` and `release`.
3. The watcher.
4. Docs (the engine's `shuyi-worktrees` pack skill is the engine's, and
   isn't edited here).

## Acceptance criteria

- [x] Two worktrees of one clone see the same journal and claims.
- [x] `claim --staged` of a resource another branch holds exclusively is
      refused, naming the holder.
- [x] Two live branches editing one line produce one `conflict` event
      within one watch interval.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*
- [x] A worker whose claim goes stale gets an `outcome-unknown`
      event closing its open start.

## Tests required

- Integration: two worktrees of a temporary repository; each case above.
- Unit: the journal's append under concurrent writers (two threads).

## Completion notes

`shuyi-crew journal|claim|release|watch` keep the live state in
`<git common dir>/shuyi-crew/` (`docs/live-state.md`). `store` holds the
`lock` file (`File::lock`), `journal.jsonl` and `claims.ron`. An event
is appended under the lock as one whole line, synced before the lock is
let go. Its id is `E<n>`, one more than the last whole line's. A reader
takes only lines ending in a newline, and the next writer cuts off a
crash's half line. `claims.ron` is written beside and renamed over. The
schema is `crates/shuyi-crew/schemas/journal-event.v1.json`, and a test
keeps its kinds and fields the same as the code's. Each event carries
the branch and the head commit it was written at (2925, row 67).

`claim --staged` (and `claim <path>...`) maps the paths to resources
through a new optional `commands.resources` in `shuyi-crew.ron`. The
paths go on its standard input, and it prints `{"resources": [{"id",
"exclusive", "paths"}]}`. Every path is also `path:<path>`, never
exclusive. A resource another live branch holds exclusively refuses
the claim, which claims nothing, exit 1, naming each resource, its paths,
the holder's branch and worktree, and `shuyi-crew release --holder
<branch>`. With an `origin`, an exclusive claim is also the ref
`refs/shuyi-crew/claims/res/<h>` (16 hex digits of the id's SHA-256),
pushed with an empty lease from a commit of the empty tree. Its helper,
`refs.rs`, is cut from the engine's `crates/cli/src/refs.rs` and its
header says so. A ref another clone holds refuses the claim and names
that branch. Offline, the claim is local only, with a warning, and
the next claim pushes it again. A release deletes the ref with a lease
on its own commit. A run is live while its branch and worktree exist.
Each `claim` and `watch` pass first lets go of a gone run: a `release`
event, and an `outcome-unknown` event closing each start it left open.
`watch` merges each pair of live branches, and each with `--base`
(`origin/main`), with `git merge-tree --write-tree`. The journal's last
word on a pair is its state, so a lasting conflict is one event, and a
`cleared` event follows when the pair merges again. `--once` runs one
pass.

Either-order items: `engine#3716` isn't done, so this ticket defines
`rework` (`item`, `caused_by`). 3739 isn't done, so there is nothing to
do for it.

Tests: `tests/live.rs`, on temporary repositories. It covers two
worktrees sharing one journal and claims, the refusal naming its
holder, a second clone refused through a bare `origin`, an offline
claim, a gone worktree's `outcome-unknown`, one conflict event over two
passes and then `cleared`, and `rework` and `finish`. The unit tests
cover two threads appending 100 events (ids `E1`..`E100`, each event
in the file), a half-written line never read and cut off, the claims
round trip, open starts, the schema and the ref name.

Deviations:
- Not split, though past 1,000 lines (about 1,900 with the docs).
  Moving the watcher out would save about 200 lines and leave its
  criterion unchecked. Most of the size is the tests on real
  repositories.
- `--once` and `--base` on `watch`, `claim <path>...` beside
  `claim --staged`, and `journal start|finish|rework`, which write the
  events the ticket names. `--once` is how a test runs one interval.
- A clone with no `origin` makes no local ref (ADR-0187's `git
  update-ref` CAS). Its claims are in `claims.ron`, written under the
  lock that every worktree of the clone shares, which gives the same
  guarantee.
- The engine's half, a `resources` command for its profile, isn't asked
  of the engine yet. Nothing here needs it, since the tests use a fake
  project, and without one each path is its own non-exclusive resource,
  so a claim is never refused.
- 3701's notes say 3703 loads a graph and hands it to `plan`. This
  ticket's scope has no loader. It belongs to 3708's loop (`status` ->
  `plan`).

Follow-ups: none (the mod's hook that runs `claim --staged` before a
commit and on a write is 3721's; the conductor's pause on a `conflict`
event is 3708's).
