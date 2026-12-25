---
id: "0234"
title: "`status`, `plan` and `step` size the worktrees without opening every file in them: about 23 s of the CPU of one `status` went there"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0234 — `status` sizes worktrees without opening every file

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

Measured on 2026-12-24 and 25 on Nick's machine (24 logical processors),
one run each, a command's whole process tree counted by a Windows job
object. Other work kept the machine at 99 to 100% busy all the while, so
CPU seconds are the figure to trust, and wall times are longer than on a
quiet machine.

One `shuyi-crew status --json` in this repository, with a course of four
workers, took 33.4 s of CPU, 79% of it in the kernel, 174 processes and
49 s. A second, watched, took 79 s. The program's own CPU stood at 0.5 s
until every project command had ended, then rose to 23.8 s in the last 28
s, one thread at full load, with no command running but one `git remote`.

By the code and the order of the calls, that is two walks of folders:

- `AtWork::walked` (`plan.rs`) sizes each running worktree for the cap,
  up to `session.disk_mib` (10 GiB by default);
- `Extra::read` (`kept.rs`) sizes up to six kept worktrees for the line
  that shows their size.

A worktree here has about 80,000 files, nearly all in `target/`.
`machine::walk` calls `symlink_metadata` on each path, which on Windows
opens and closes each file. `DirEntry::metadata` gives the same answer
there from the listing already read, and follows no link on any system. A
script that walked the same folder both ways took 1.3 s of CPU against
1.9 s, its own overhead in both.

`plan` and `step` walk too (`at_work`); the pane doesn't (0045).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/machine.rs`, `crates/shuyi-crew/src/kept.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/status.rs`, `changelog/0234.md`

**In:**
- **The walk reads each entry's own metadata** and opens no file. On
  Unix it still counts allocated blocks, and a linked file once.
- **A size is kept for ten minutes** in the store's folder, by worktree,
  with when it was read, and used by both walks. One that can't be read is
  measured again.
- **The cap skips the walk when it can't matter:** with free disk for
  more sessions than another limit allows even if the running ones held
  nothing, what they hold changes no answer.
- What `status` shows stays: a size, and `at_least` past the entry limit.

**Out (do not do):**
- The project's own commands, which took the rest of that `status`: one
  `cargo xtask` for each item's footprint and for each pull request.
- Deleting or shrinking any worktree.

## Implementation steps

1. Count and time the walk alone, before.
2. The entry's metadata; measure again, as it may be enough to drop the
   kept size. If so, leave that out and say so in the notes.
3. The cap's skip.

## Acceptance criteria

- [ ] `status` in this repository, with four workers and their
      `target/` folders, spends at most 5 s of CPU of its own (23.8
      before), by the same reading as step 1's.
- [ ] The sizes of the existing tests (`machine.rs`, `kept.rs`) come out
      the same, a link inside the folder included.
- [ ] The cap is the same with the walk skipped as with it, over the
      cases of the tests in `cap.rs` and `plan.rs`.
- [ ] A test counts the folders read, never the seconds, and fails when a
      second call within ten minutes walks again (or, without the kept
      size, when a skipped walk happens).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those the criteria name; the count is the guard.

## Completion notes

*(Filled in by the session that completes the ticket.)*
