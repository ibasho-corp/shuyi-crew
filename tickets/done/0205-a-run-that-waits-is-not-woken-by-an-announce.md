---
id: "0205"
title: "A finished run that only waits, for the land lock or its merge, is not messaged by another run's announce, a landing or an overlap, so its ended worker isn't woken to say nothing"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0205 — A run that waits is not woken by an announce

## Context

Found by the conductor of the 0.3.1 course on 2026-12-23. 0150, 0190
and 0179 each announced and woke four finished workers (0135, 0150,
0176 and 0198 among them). In Claude Code a message resumes an ended
sub-agent, so each one's whole context (170K to 330K tokens here) was
read again to find "no overlap, no reply", and each sent the conductor
another full hand-back. The wakes and their sizes are the conductor's
count, not checked again here. The journal shows the four waiting when
0179 and 0190 started (E2789, E2790): each one's last `finish` is
`ended-unfinished` with `waits: lock` (E2736, E2761, E2720, E2755). When
0150 started (E2712), only 0191 waited yet, so whom its announce woke is
unconfirmed.

**The fault.** `announce` takes every other open start of the course as
a peer (`journal_peers` in `announce.rs`, 0124), and `judge` tells any
session whose project says its item is open, or whose start is open. A
run that waits keeps its start open and its item isn't done, so it is
told. `Started`, what `announce_cmd.rs` keeps of a start, doesn't carry
what the run waits for, though the journal says it and `store::waits`
reads it (0195). 0195 took such a run's worker slot away; nothing took
it off the list of who is told.

The same wake comes by three other ways, from the text alone (read, not
seen in this course):

- the announce step's later messages (a second `[shuyi-intent]`, and
  `[shuyi-landed]` to everyone told at the start): a peer at work then
  may only wait now;
- the conduct skill's `overlap` row, which tells both runs;
- its `finish landed` row for a speculative peer (0125), and any other
  row that messages "its worker" while that run waits.

**Nothing is lost by the silence.** The watcher still reads a waiting
run's worktree and journals its pairs (E2752, 0135 with 0150, while 0135
waited for the lock). The run that announces is the one with work left:
it can read the waiting run's branch, writes against it and lands
second. The waiting run hears of an overlap when it is resumed.

**What only a waiting run can act on** goes through the conductor, who
resumes it on purpose: its turn at the lock, its pull request closed or
failing, a conflict it must merge before it can land, the user's word.
A peer that needs a change in a waiting run's branch asks the conductor.

Builds on 0066, 0124, 0126 and 0195. 0113 did the same for a session
whose pull request merged. 0133 changes the same files for Codex and
isn't a blocker: whichever lands second keeps both.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/announce.rs`, `crates/shuyi-crew/src/announce/tests.rs`, `crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/src/announce_step.md`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/announce.rs`, `docs/announce.md`, `docs/schemas/announce.v1.json`, `docs/live-state.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `xtask/tests/skills.rs`

**In:**
- **`announce` leaves a waiting run out**, under a new reason `waiting`,
  whichever source named it (the journal or `--sessions`) and also when
  the project answers that its item is open. A project's `done` still
  wins. What it waits for is `store::waits`' answer, never a second
  reading of the journal: a run resumed since (a later `session` event)
  is at work and is told.
- **The announcing run still learns of it**: the line names the item,
  its branch, what it waits for, and which of the announced files that
  branch changes, when git can say (a failed read is a warning, not a
  refusal). The step says what to do: read that branch for a shared
  file, write against it, land second.
- **The record** names it (`Coordinated: <item> only waits, not told`),
  and `no peers` isn't written when a waiting run was left out.
- **The step's later messages**: before a follow-up or a
  `[shuyi-landed]`, a peer that now only waits is sent nothing, except
  one that said it waits for this item to land (0076).
- **The conductor**: the `overlap` row, and each other row that messages
  a run's worker, says a waiting run isn't messaged unless the event is
  one only it can act on, with that list in one place. On an overlap
  only the run at work is told.
- **The resume carries it**: a waiting run that is resumed is told of
  the overlaps still open that name it, as the skill says today of a run
  the conductor paused.

**Out (do not do):**
- A run at work: it is told as today, overlap or not.
- A run that ended with work left (no `waits`): as today.
- Holding messages for a later delivery (3731), or telling the runs that
  wait of a landing (3752).
- How the harness treats a message to an ended worker.

**Estimated size:** about 250 lines, half of them tests.

## Implementation steps

1. `Started` carries what its run waits for, filled from `store::waits`;
   `judge` and the new reason; the schema.
2. The shared files, read in `announce_cmd.rs` (`announce.rs` is pure).
3. The step, the skill's rows, the brief, `docs/announce.md`.

## Acceptance criteria

- [x] In a course with one run at work, one that waits for the lock and
      one that waits for its merge, `announce --json` tells only the
      first and lists the other two as `waiting`, each with its branch
      and what it waits for.
- [x] The same holds with `--sessions` listing them and
      `commands.sessions` answering `open` for both.
- [x] A waiting run resumed since (a `session` event after its `finish`)
      is told, and one that ended with work left is judged as today.
- [x] A waiting run whose branch changes an announced file is listed
      with that file.
- [x] The `Coordinated:` lines name each waiting run left out, and never
      say `no peers` beside one.
- [x] The step and the conduct skill say who isn't messaged, the
      exceptions and what a resumed run is told; `xtask/tests/skills.rs`
      fails, naming the file and 0205, when either sentence goes.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `announce/tests.rs`: the verdict for each `waits`, for a resumed run,
  and for a project that answers `open` or `done`; the record.
- `tests/announce.rs`: the course above from a real journal, with a
  shared file.
- `xtask/tests/skills.rs`: the required phrases.

## Completion notes

`announce` reads what each open start waits for from `store::waits` and
leaves a run that only waits out, under the new reason `waiting`, from
the journal and from `--sessions` alike. Its row holds `waiting`: the
branch, `waits_for` (`merge` or `lock`) and `shared`, the announced files
the branch changes. The step, the conductor's skill, its event table and
the worker's brief say who isn't messaged, the exceptions (one list, in
the skill's step 3) and what a resumed run is told.

Choices a reader wouldn't expect:

- A waiting run is told after all when its project answers `open` for
  another item than the one that waits, or when the same session handle
  also has a start at work: the session is at work then.
- A waiting run with no handle, or whose worktree is gone, is `waiting`,
  not `unreachable`: nobody has to reach it.
- With a waiting run and an unreachable one and nobody told, each has its
  own line, so the record never says `no peers` beside a waiting run.

Not run here: the whole suite of `AGENTS.md` rule 9. The course's landing
rule of 2026-12-24 leaves it to CI, which runs it on three systems. Here:
the format check, clippy and the tests of the crates changed, and the
ticket lint.

Coordinated: told 0206 (`a5083b3dbda0a7b2d`) before the first edit
Coordinated: 0206 (both add to `xtask/tests/skills.rs`, no shared piece
and no order: whoever merges second resolves it)
Coordinated: 0185 (both change the conduct skill, its event table,
`docs/live-state.md` and `xtask/tests/skills.rs`, no shared piece and no
order: whoever merges second resolves it)

Guard: `a_run_that_only_waits_is_listed_with_its_branch_and_files_and_never_told`
in `crates/shuyi-crew/tests/announce.rs`,
`a_run_that_only_waits_is_left_out_and_one_at_work_is_told` in
`crates/shuyi-crew/src/announce/tests.rs`, and the phrases of 0205 in
`xtask/tests/skills.rs`.

Follow-ups: none
