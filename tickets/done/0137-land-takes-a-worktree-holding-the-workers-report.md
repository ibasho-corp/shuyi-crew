---
id: "0137"
title: "`land` no longer refuses a worker for following its own brief: the worker's report is written outside the worktree, under Shuyi Crew's store, so the worktree is clean when `land` looks"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0137 — Land takes a worktree whose worker wrote its report

## Context

On 2026-12-20 the worker of 0124 followed its brief: it wrote its
report to `<worktree>/work-report.json`, "uncommitted", ran `shuyi-crew
report 0124 --file …`, then `shuyi-crew land 0124`. `land` refused:
"the worktree has changes: commit them, or set them aside, before
landing". The worker moved the file out by hand and wrote journal
problem E926: "land refuses the worktree as changed while the
untracked work-report.json the brief says to leave uncommitted there
is present".

Both halves are Shuyi Crew's own, and they contradict each other:

- the brief (`crates/shuyi-crew/src/conduct.rs`, *Your report* and
  *You land your own item*; its copy in
  `studio/skills/conduct/references/worker-brief.md`) tells the worker
  to write `{worktree}/work-report.json`, uncommitted;
- `land` (`land.rs`, `clean`) refuses any untracked file, with reason:
  a failed landing's cleanup resets the branch and runs `git clean
  --force -d`, so an untracked file left there would be deleted.

`land`'s rule is right and stays. The brief is wrong: it puts a file
of Shuyi Crew's own protocol into the project's worktree. `AGENTS.md`
rule 5 already says where Shuyi Crew's state goes: under `<git common
dir>/shuyi-crew/`. The existing test
(`a_started_item_with_no_report_is_held_and_lands_after_its_report`,
`tests/land.rs`) didn't catch it because it picks its own path for the
report, not the brief's.

The class (`AGENTS.md` rule 14): every file the brief, a skill or a
command of Shuyi Crew asks a worker to leave uncommitted in its
worktree. On 2026-12-20 the report is the only one
(`grep -n -i uncommitted crates/shuyi-crew/src/conduct.rs`); the guard
below fails for any that is added.

Builds on 3708 (the report), 0107 (`land` holds a started item until
its `report`).

**Ready on landing:** it was written during the course and held, at
Nick's word of 2026-12-20, only until the three coordination fixes
(0124, 0125 and 0126, the last sev0) landed, which they have.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/report.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/tests/land.rs`, `crates/shuyi-crew/tests/conduct.rs`, `crates/shuyi-crew/tests/report.rs`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `docs/live-state.md`, `docs/land.md`, `CHANGELOG.md`

**In:**
- **The report's file is under the store.** The brief names one path
  for it outside every worktree: `<git common dir>/shuyi-crew/reports/
  <branch>.json`, written out in full by `step` in each brief, as the
  worktree's path is today. `shuyi-crew report <item>` with no
  `--file` reads that path for the branch it runs on; `--file` stays
  for any other path.
- **`land`'s refusal names the files.** When the worktree isn't clean,
  the refusal lists the changed and untracked paths (at most 10, then
  a count), so a worker sees which file it is without a second
  command. When one of them is named `work-report.json`, it adds where
  the report belongs.
- **The words.** `conduct.rs`'s brief,
  `references/worker-brief.md`, and `work-ticket` where it names the
  report's file say the store's path and no longer "uncommitted" in
  the worktree. `docs/live-state.md` lists `reports/` among the
  store's files (lost without harm once `report` has journaled it);
  `docs/land.md` says what `land` asks of the worktree.
- **The guard.** A test renders the brief `step` gives a worker, does
  to the letter what it says about files (writes the report where the
  brief says, runs the `report` call the brief prints), then runs the
  brief's `land` call, and the item lands. A second test reads the
  rendered brief and both skill files and fails if any of them tells a
  worker to leave or write an uncommitted file in its worktree.

**Out (do not do):**
- Letting `land` run on a worktree with untracked files, or teaching
  it to skip some by name: its cleanup would delete them.
- An entry in the project's `.gitignore` or `.git/info/exclude`: the
  first is the project's file, and an ignored file in the worktree is
  still a file of ours in the project's tree.
- Changing the report's schema or what `report` checks.

## Implementation steps

A suggested plan; say where order matters and why.

1. The guard's first test, failing: the brief followed to the letter,
   then `land`. It reproduces E926.
2. The store's path in `step`'s brief and `report`'s default.
3. `land`'s refusal with the paths.
4. The skills and docs, then the second test over their words.

## Acceptance criteria

- [x] A test that follows the rendered brief to the letter (the
      report written where it says, its `report` call, its `land`
      call) lands the item; on today's `main` the same test fails with
      "the worktree has changes".
- [x] `shuyi-crew report <item>` with no `--file` reads `<git common
      dir>/shuyi-crew/reports/<branch>.json`, and says the path when
      the file isn't there (a test each).
- [x] `land` on a worktree with one untracked and one modified file
      refuses, naming both paths; with 15, it names 10 and the count
      of the rest (a test).
- [x] A test fails when the rendered brief,
      `references/worker-brief.md` or `work-ticket` tells a worker to
      leave or write an uncommitted file in its worktree.
- [x] `git status --porcelain --untracked-files=all` in the worker's
      worktree is empty after the brief's `report` step (asserted in
      the first test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/land.rs`: the brief followed to the letter
  lands; the refusal's paths and its bound.
- `crates/shuyi-crew/tests/report.rs`: the default path, present and
  missing.
- `crates/shuyi-crew/tests/conduct.rs`: no uncommitted file asked of a
  worktree, over the rendered brief and the two skill files.

**Estimated size:** about 200 lines, most of them tests.

## Completion notes

The brief has the worker write its report to `<git common
dir>/shuyi-crew/reports/<branch>.json` (`Store::report_file`), whose
folder `step` makes; `report` reads that file when `--file` is left out,
the one of `--branch` when it is given. `land`'s two refusals of a
worktree with changes, before the lock and once it is held, name the
paths.

Choices a reader wouldn't expect:
- The brief's `report` call still says `--file`, with the store's path: a
  worktree on an older branch runs its own older build, whose `report`
  needs it.
- `work-ticket` never named the report's file, so it gained the words on
  where it goes rather than losing the old ones.
- The watcher still reads no overlap in a `work-report.json` at a
  worktree's root: a run started with an older brief writes one. Its name
  moved to `report.rs`, which `land`'s refusal reads too.
- With the ids now known, 0073 and 0143 name 0137 for its placeholder and
  0074 names `engine#4063` for its own; the xtask test that pinned 0074's
  placeholder pins the id in its `blocked_by`.

Coordinated: no peers

Guard: `a_worker_that_follows_its_brief_to_the_letter_lands`
(`tests/land.rs`, which failed with "the worktree has changes" before the
fix) and `no_worker_is_told_to_leave_an_uncommitted_file_in_its_worktree`
(`tests/conduct.rs`).

Follow-ups: none
