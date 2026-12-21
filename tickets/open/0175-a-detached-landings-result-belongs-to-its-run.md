---
id: "0175"
title: "A detached landing's result belongs to its run: one admission at a time, a recoverable owner, and pushed told from merged"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0175 — A detached landing's result belongs to its run

## Context

**Ready on landing:** it fixes code 0142 adds, and needs nothing else.

0142 added `land --detach`: a supervisor process runs `land`, journals
`detached-start` before it and `detached-finish` after, and keeps a
holder file (its pid and start time) beside the log while it runs.
CodeRabbit's review of 0142's PR (#132) found gaps in who owns that
result. 0142 fixed the small ones: the holder now stays when the finish
can't be journaled, `step`'s `detached` rows show only a step started
after the open run's start, and the conduct skill's `detached-finish`
row tells a push for a pull request from a merge. These remain:

- **Admission isn't atomic.** `land --detach` reads that no detached
  step is open, then appends its `detached-start` under the store lock
  without checking again. Two callers can both pass, and the second
  start replaces the first in `detach::steps`. The first's finish then
  matches no retained start, so its result is lost while
  `land --detached` reports the second's (`detach.rs`, admission and
  `steps`).
- **Startup and orphans aren't told apart.** The `detached-start` is
  journaled before the supervisor writes its holder. With no holder,
  `step` reads the step as running and tells the conductor to wait;
  admission reads the same state as free to replace. A supervisor gone
  before it wrote the holder leaves the conductor waiting with no finish
  to wake it.
- **The reader goes by item, not by run.** `land --detached <item>`
  prints the item's last detached call, whichever run started it.
- **Exit 0 isn't always landed.** On the pull-request path `land` exits
  0 once it has pushed, with the land lock held until the merge. Wherever a
  worker's brief or the conduct skill reads 0 as `finish <item> landed`,
  the run is closed, and its worktree can be removed, before anything
  merged.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/unattended.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/land.md`

**In:**
- Admission and the `detached-start` append made one step under the
  store lock: a second caller finds the first's start and starts
  nothing, so the first's result stays readable.
- One owner state, read the same way by admission, `step` and `status`:
  starting (a start with no holder, younger than a bound), running
  (holder alive), gone (holder dead, or no holder past the bound), and
  finished. A gone step is the only one that may be replaced.
- `land --detached <item>` prints the step of the item's open run, and
  says so when that run has none.
- Exit 0 of `land` told apart from a merge wherever a brief or the
  skill acts on it: pushed for a pull request means the run waits on the
  merge, never `finish landed`.

**Out (do not do):**
- How many uses of a read id a detached landing charges (0176).
- Any change to foreground `land`'s own locking.

## Implementation steps

1. Recheck "no open step of this item and call" inside the lock that
   appends `detached-start`, and refuse with the open step's id.
2. Give the starting state a bound (the command deadline is a natural
   one) and write `Step::state()`, which admission, `step` and `kept`
   all use.
3. Filter `land --detached` by the open run's start, as `step` does.
4. Read `land`'s last line, or a field it adds, for pushed against
   merged, in the brief and the skill.

## Acceptance criteria

- [ ] Two `land --detach` calls for one item at once: one starts, the
      other is refused naming it, and the first's finish is what
      `land --detached` prints.
- [ ] A `detached-start` with no holder past the bound reads as gone in
      `step`, `status` and admission alike, and may be replaced; before
      the bound it is starting, and may not.
- [ ] A run started after an earlier run's detached landing reads no
      detached result in `land --detached` until it starts one.
- [ ] A landing that pushed for a pull request is never journaled
      `landed` by a worker or the conductor following the brief or the
      skill.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: two concurrent detached admissions; an orphaned start
  past the bound; a re-opened item's reader.
- Unit: the owner state's four cases.

**Estimated size:** medium.

## Completion notes
