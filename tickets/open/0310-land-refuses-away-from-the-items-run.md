---
id: "0310"
title: "`land` of an item whose run is on another branch refuses before its first step, and names the run's worktree and branch; `report` and `announce` do too"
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

# 0310 — `land` refuses away from the item's run

## Context

Seen here on 2027-01-01, on 0.4.1 (journal E6681 to E6685).
`shuyi-crew land 0282` was run from the conductor's checkout, on
`claude/studio-as-mod-4058e4`. 0282 had an open run (E6653) on
`t0282-up-next-shows-the-courses-order`, with pull request #269. `land`
charged the read id, brought the base in, ran the checks and **pushed the
conductor's branch to GitHub**, journaling each step as 0282's. Only then
did it say:

> 0282 isn't merged by `land`: no run of Shuyi Crew's started 0282 on
> `claude/studio-as-mod-4058e4`

The pushed copy was deleted by hand.

**The cause**, read in the code:

- `land()` in `land.rs` takes the branch checked out where it is called
  (`worktree_branch`). The item's id only names the landing.
- The one question "is this the item's run?" is `is_a_runs` in
  `land/merge.rs`, asked by `hold` after the push.
- `unreported` looks for the item's open start *on this branch*. With none
  there it takes the landing for one the user runs by hand, though the item
  has an open run elsewhere.
- `pass_gate` in `main.rs` journals the read id's use (`ack`) before
  `land` is called at all, and `detach::start` journals a
  `detached-start`.

**What a landing with no run keeps** (0107, 0131): an item with no open
start on any branch lands from the branch it is on: it is rebased, checked
and pushed, and the user merges it.

**The other calls that take an item and act on the current branch:**

| Call | From another branch today |
|---|---|
| `report <item>` without `--branch` | The gap: `start_of` falls back to the item's last start, so this branch's changed paths are journaled as that run's report. That also lifts `land`'s hold for a missing report. |
| `announce <item>` | The gap: its message says the item is worked on this branch. |
| `journal ask`, `answered`, `scope --accept` and `--decline` | Refuse: no open start on this branch. |
| `journal finish`, `usage`, `pause`, `resume`, `problem`, `preview` | Made for the conductor: they name the run by the item, `--branch` or `--start`, or refuse. They act on no branch's content. |
| `journal start` | Opens a run on this branch, which is what it is for. |

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/report.rs`, `crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/tests/land.rs`, `crates/shuyi-crew/tests/report.rs`, `crates/shuyi-crew/tests/announce.rs`, `docs/land.md`, `changelog/0310.md`

**In:**
- **One answer, shared by the three calls**, to "may this branch act for the
  item?": yes when the item has an open start on this branch (a sub-agent's
  branch under the run has its own), or no open start at all. No when its
  open starts are all on other branches.
- **`land <item>`, `--detach` included, refuses on a no** (exit 3, as the
  other refusals) before anything else: no read id charged, no journal
  event, no log folder, no fetch, rebase, check or push. A rebase a killed
  landing left in progress is still read as its branch (`worktree_branch`),
  so running a landing again works as today.
- **The refusal names the worktree and the branch** of each open run of the
  item, as its start records them, and the call to run there. A start no
  chat has taken yet has no branch (`adopt::awaits`): it says so instead.
  It also says what to do when that run is over: `journal finish <item>
  abandoned --start E<n>`.
- **`report <item>`** without `--branch`, and **`announce <item>`**,
  refuse on the same no, with the same text and nothing journaled. With
  `--branch`, `report` works from anywhere, as today; a branch that isn't
  the run's is refused too.
- `docs/land.md` says where `land` runs, and what it refuses.

**Out (do not do):**
- Landing the run's branch from another worktree, or going there by itself.
- Finding the run by the branch's name or the pull request's.
- A run of the same item in another clone.
- `report` after its run ended: with no open start it falls back to the last
  start as today.
- `is_a_runs` in the merge: it stays, as the landing with no run needs it.

## Implementation steps

1. The shared answer beside `open_starts` in `store.rs`, with a unit test
   of each case.
2. Ask it in `main.rs` before `pass_gate`, for `Land` with an item. The
   order matters: the gate journals the `ack`. The landing that a detached
   call's supervisor runs is asked too, and its refusal is its
   `detached-finish`.
3. `report` before it runs the project's commands, `announce` before it
   reads the sessions.
4. `only_a_runs_item_that_leaves_the_profile_alone_is_merged` in
   `tests/land.rs` lands 0001 from another branch than its run's and expects
   a push without a merge. That half of it now expects the refusal; 0002,
   with no run, stays as it is.

## Acceptance criteria

- [ ] `land <item>` from a branch that isn't its open run's exits 3 and names
      the run's worktree and branch. The journal, the branch, `origin` and
      the read id's uses are as before the call; the same for `--detach`.
- [ ] An item with no open run lands from its branch as today: pushed, and
      left to the user to merge.
- [ ] A run's landing in its own worktree works as today, run again after it
      was killed in its rebase too.
- [ ] `report <item>` and `announce <item>` from such a branch refuse the
      same way, and `report` journals nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: the refusal, with and without `--detach`, comparing the
  journal and `origin`'s branches before and after; the landing with no run;
  a start no chat has taken yet.
- `tests/report.rs` and the announce tests: the refusal, and `report
  --branch` from the conductor's checkout.

**Guard (planned):** the `tests/land.rs` refusal test, and the unit test of
the shared answer.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
