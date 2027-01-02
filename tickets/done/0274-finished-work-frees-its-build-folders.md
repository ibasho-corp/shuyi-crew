---
id: "0274"
title: "A finished run that only waits for its merge keeps its code and loses its build folders, by itself in `step`; an abandoned or left run too, and a landed run's worktree never stays because no end of its session was journaled"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2027-01-02
---

# 0274 — Finished work frees its build folders

## Context

Nick, 2026-12-30: "fyi -- we probably should have this auto clean up live
in crew, for after merge & the worker chat agrees it is done w the conductor
checking on it". He sent it with a message of his Shuyi Engine chat: the
build folders had come to about 1,459 GB, 856 GB of it from that course, as
"Every finished change in this course kept its whole build folder while it
waited to be merged". That chat deleted them by hand.

**What Crew does today.** `step` removes the whole worktree of a landed run
(`remove_landed` in `step.rs`, `removal.rs`; 0102, 0134, 0215). Before the
landing it frees nothing.

**What that leaves**, read on 2026-12-30 from the two clones' journals and
folders, by each worktree's last start:

| Its run | Shuyi Engine | this repository |
|---|---|---|
| landed, worktree gone | 53 | 93 |
| `ended-unfinished`, waits for its merge | 35, all with `target/` | 3 |
| `capped:context` | 3 | 0 |
| `abandoned`, a worktree `step` made | 1 | 5, without `target/` |
| landed, `step` made it, no end of its session journaled | 0 | 4 (0189, 0226, 0256, 0263) |

Not in it: open runs, and landed ones in folders no `step` made (44 here, 1
in the engine), which aren't Crew's to delete. So nearly all of it is
finished work that waits for its merge.

- **The waits are hours, not days.** The 35 had ended 0 to 9 hours before.
  Of the engine's runs that waited and then landed, the longest took 32
  hours from their last `finish`. A rule that waits a day, or the engine's
  own `trim-targets` (no build in 3 days), would have freed next to nothing.
- **Few come back.** 9 of the engine's 72 runs that waited for a merge were
  worked on again, 2 minutes to 7 hours later; here 20 of 67, eight of them
  within 15 minutes. What coming back costs is one cold build: 2 min 41 s
  for the engine's tests (its ADR-0121).
- **A trap in the same journal:** one `abandoned` run there (E48, item
  `--help`, started by hand) has the user's main checkout as its worktree.
  "Abandoned, so delete its build" would have emptied that one.

**Folders, not a command.** Crew knows no build folder (`AGENTS.md` rule 4),
so `shuyi-crew.ron` names them. A command could delete anything, and would
itself build something first in many projects; `trim-targets` looks at all
worktrees at once and spares those built lately, which these are. With a
folder's name Crew can check for itself that it is inside the worktree,
ignored by git and no link.

**Nick's two conditions** are the rules below: the worker said it is done
(its `finish`, or its session's end), and the conductor's part is `step`'s
own look before anything goes.

**A feature, not a fix:** it adds an option to `shuyi-crew.ron`
(`tickets/README.md`, *Releases*). An older Crew refuses a file with a field
it doesn't know, so a project names it only once its pin has this.

**Beside other tickets:**
- 0246: the last folder of a chat, whole, after its landing. It says when a
  chat is done with a folder; this ticket leaves a folder a chat still sits
  in (`next::sits_in`) alone.
- 0236: the claims of a merged branch with no start. It removes no folder.
- 0217: the mod journals a worker's end, so fewer landed worktrees lack
  one. The rule here is for those that still do: another harness, the mod
  not running, a crash.
- 0245: when a course is over. The rules here ask nothing of the course.
- Done: 0134 and 0215 (a landed worktree), 0137, 0195 (a run that only
  waits), 0234 (sizing without opening files, a size kept ten minutes).

`effort: high`: it deletes folders on the user's disk by itself.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/output.rs`, `crates/shuyi-crew/src/output/tests.rs`, `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/share.rs`, `crates/shuyi-crew/src/process.rs`, `crates/shuyi-crew/src/watch/question/tests.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/removal.rs`, `crates/shuyi-crew/src/kept.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/tests/output.rs`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `docs/course.md`, `shuyi-crew.ron`, `changelog/0274.md`

`output.rs` (both) is new.

**In:**
- **`session.build_folders: [String]`** in `shuyi-crew.ron`, default none:
  folders inside a worktree that a build writes again, such as `target`.
  Each is a relative path with `/`; `shuyi-crew check` refuses an absolute
  one, `..`, `.git`, an empty one and a glob. It is read from the
  conductor's checkout, never from an item's branch. **Without it, nothing
  below but the landed worktree's rule happens.** This repository names
  `target`.
- **Whose folders go.** Only of a worktree a `step` or `next` made (its
  start has a harness, and it isn't the app's, `adopt::is_the_apps`), which
  git lists as a linked worktree of this clone; never the main checkout, nor
  the one the call runs in. No open run on it but the one looked at. And:
  1. **waits for its merge** (`waits` says `Merge`) and its pull request's
     last verdict is `ready`: at the next step. While it is `waiting`
     (checks running, a review due, a draft) or `needs a fix`, the output
     stays, as its worker may well be back;
  2. **`abandoned`**: at the next step;
  3. **any other run whose session ended and that nobody took over**
     (`capped`, `errored`, `ended-unfinished`, and a wait of 1 whose verdict
     isn't `ready` or can't be read): six hours after its last sign.
  The verdict is the one the step has just read, or the journal's last
  `pull-requests` event: no read of the host is added.
- **A sign** is any event of the run or its branch: a handle, a question, an
  answer, a claim, a `finish`. Six hours is longer than the five-hour usage
  window that a cut-off worker waits out. It is one constant, for all of
  this ticket.
- **Crew's own look**, right before a folder goes, the journal read again
  under the store's lock:
  - the run's session has ended (`session_ended`'s rule, 0215), and the run
    isn't one this step launches or resumes;
  - no process runs in the worktree (`process::running_in`); when that can't
    be told, nothing goes;
  - uncommitted changes stay on disk whatever happens, as only build folders
    go; but they are a sign of work, so 1 and 2 wait the six hours too;
  - the folder is a real folder: neither it nor a part of its path under the
    worktree is a link or a junction, and its real path is inside the
    worktree's;
  - git ignores it (`git check-ignore`) and tracks no file in it, and no
    worktree git lists is inside it.
- **Moved first, deleted after.** The folder is renamed, in one move, into
  `<git common dir>/shuyi-crew/removing/`. Windows refuses the move while a
  file in it is open: then nothing is touched, and the next step looks
  again. So does a move to another volume, which is never made a copy. From
  the move on, a resumed worker builds into a new folder and no deletion can
  meet it.
- **The deletion never holds up `step`.** One process in the background, one
  for the clone at a time, at the priority below normal, deletes what
  `removing/` holds, one folder after another, following no link. A file it
  can't delete is left for the next one, and so is what a killed one left.
  Nothing outside `removing/` is ever its to delete.
- **Measured by deleting.** It adds up the length of each file as it goes,
  from the folder's listing (0234), so there is no walk of its own. A freed
  worktree's rows leave `sizes.json`.
- **A look costs little:** a run whose build folders aren't there is passed
  over by one `stat`, and processes are listed once a step, only when some
  run's folder could go.
- **The landed worktree's build folders go the same way**, before
  `removal::remove` empties the rest, once that worktree is known to be
  clean and nobody's. `step` then no longer waits while gigabytes are
  deleted.
- **A landed worktree doesn't stay for ever.** Where Crew itself wrote the
  `finish landed` and no end of the session is journaled, `at_work` keeps it
  as today until six hours have passed since both the landing and the last
  sign; then it goes by the other rules, all of which hold: no process in
  it, no change, not locked. This is for a worktree Crew made; a session's
  own is as today.
- **What is said.** The step's answer gains `freed` (how many runs, bytes).
  Its prose is one line, "Freed 412 GiB: the build folders of 17 finished
  items.", said by the first step after the deletion, and only from 10 GiB
  on; less is kept and added to the next. It wakes nobody (`StepV1::asks`
  leaves it out), and a folder that couldn't be moved is no line.
- `docs/course.md` (*The bookkeeping runs off the turn*), `live-state.md`
  (the store's files, *When a landed run's worktree goes*) and
  `shuyi-crew-ron.md` say it, with the cost: work that comes back to such a
  worktree builds once from nothing, and whatever else a worker left in a
  build folder is gone.

**Out (do not do):**
- The worktree, the branch or any file git tracks of a run that hasn't
  landed.
- An open run whose session has no journaled end: it can't be told from one
  at work.
- A folder the Claude app made, or one a person made: not Crew's.
- Trimming part of a build folder, or a shared build folder outside the
  worktrees.
- Naming Shuyi Engine's folder: its own change, once its pin has this.
- Build folders that already lie in worktrees no start names.

## Implementation steps

A suggested plan.

1. The field and `check`.
2. Which folders may go, as a pure function over the events, the verdicts
   and the time; the table of the tests below first.
3. The look at the folder and the move. Before the deletion: a mistake here
   is the one that costs a user something.
4. The background deletion, `detach.rs` as the model for starting it.
5. The landed worktree: its build folders, then the six hours in `at_work`.
6. The line, the schema, the docs, this repository's `shuyi-crew.ron`. A
   change to that file is Nick's to merge (`AGENTS.md` rule 1).

## Acceptance criteria

- [x] A run that `step` made, ended with `--waits merge`, its pull request
      `ready`: after one step its build folder is gone, and its worktree,
      branch, commits, untracked files and claims are as they were.
- [x] The folder stays while the pull request is `waiting` or `needs a fix`,
      a process runs in the worktree, the session shows a sign after its
      `finish`, the run is resumed by this very step, or the processes can't
      be listed.
- [x] `abandoned` frees at once; `capped`, `errored` and `ended-unfinished`
      free after six hours without a sign, not before; a new sign starts
      the six hours again.
- [x] Never touched, each a test: the main checkout as an abandoned run's
      worktree, the app's folder, one a chat sits in, one a person made, an
      open run with no `finish`.
- [x] Never touched, each a test: a build folder that is a link or a
      junction, or lies behind one; one git doesn't ignore; one with a
      tracked file; one with a worktree inside. A link inside a build folder
      goes, and what it points to stays (on Windows with a junction).
- [x] On Windows, a file held open in the folder leaves all of it in place,
      and the next step after it is closed frees it.
- [x] `step` returns while the deletion still runs; a second step starts no
      second one; one killed halfway is finished after the next step.
- [x] A landed run closed by Crew with no end of its session loses its
      worktree six hours after its last sign, and keeps it before that, and
      with a change or a process in it.
- [x] The line is said once, from 10 GiB on, and never wakes the conductor;
      what is below is in a later line.
- [x] A project that names no `build_folders` gets the same answers and
      keeps the same folders as before, but for the landed worktree's rule.
- [x] The completion notes give, for one real build folder, the seconds of
      CPU of the step and of the deletion.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `output.rs`: which folders may go, over journals with each outcome, the
  time passed in and never slept; each refusal of the look and of `check`.
- `tests/output.rs`: the move, the deletion, the open file, the killed
  deletion, over a scratch repository with a build folder of a few files.
- `tests/course.rs`: a step from a finish to the freed folder, the landed
  worktree without an end, and the answer's line.

**Estimated size:** large, about 900 lines, half of them tests. The landed
worktree's rule stands alone, should it be split.

## Progress

- Done: the code, its tests, the docs and the archive. Pull request #271
  is open, not a draft, Auto-fix on, every check green at `b85717c3`.
  The report is written and recorded, and `land` ran once: it pushed the
  branch and said the user merges this one (it changes `shuyi-crew.ron`).
- Under way: CodeRabbit's one review, asked for once the checks were
  green and still pending at this note. Never ask for it again.
- Next: read that review, fix what is real, answer the rest once and
  resolve its threads; then a fresh read id and `shuyi-crew land 0274`,
  which says again that the user merges it. Stop there.
- This note is a commit made after the push, so origin lacks it: `land`
  pushes it, and the checks run again.
- Learned: `cargo xtask tickets pr-ready` kept saying `settling` for
  minutes with GitHub's own answer `CLEAN`, after `main` moved to
  `afaced62`. The size of the change was counted by hand instead: about
  1,000 lines of shipping code, so a review was due.
- Learned: `test-touched` stopped here at a timed test of `hosted`
  (`a_remote_that_hangs_holds_up_nothing_already_found`) on a full
  machine. Alone it passed, and so did CI.

## Completion notes

`output.rs` has all of it: whose folders may go (`may_go`, over the journal
alone), the look at a folder (`Trees::fit`), the move into the store's
`removing/`, and the process that deletes what is there. `step` calls it
last, once it knows what it launches and resumes, and `remove_landed` calls
it before a landed worktree is removed.

**Measured** on a test repository whose worktree held a copy of this
ticket's own `target/debug` (3,994 files, 2.3 GiB): the step took 0.11
seconds of CPU (git's calls not counted), 1.3 seconds of time, most of it
PowerShell starting the deletion. The deletion took 1.1 seconds of CPU at
the below-normal priority. The next step took 0.08.

Choices a reader wouldn't expect:

- The steps' tests are in `tests/output.rs`, none in `tests/course.rs`: they
  share one fixture, a worktree with a build folder.
- A usage journaled after the end is no new sign for a run that may go at
  once, and neither is the watcher's word that its pull request changed. Any
  other event of the run or its branch is, and then the six hours count.
- A run whose branch a later run took is left alone for good, as nobody can
  say whose its folder is.
- `freed` counts a run once in a line, however many folders it had. A
  deletion killed halfway doesn't say what it had deleted by then.
- The deletion is started as the supervisor of `land --detach` is, which now
  takes a priority (`detach::launch_at`). `SHUYI_CREW_REMOVING_HELD` holds it
  back for the tests.
- "One killed halfway" is tested by what it leaves, half a folder and a free
  lock, not by killing one.

Follow-ups: none
