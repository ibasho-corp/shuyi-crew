---
id: "0209"
title: "A landing never fails because of its own running program: `land` keeps a second name for the build it runs from, so the checks can replace that build on Windows"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0209 — A landing never fails because of its own running program

## Context

Landing 0135 on 2026-12-23 failed at its checks after 52 seconds
(journal E3069, exit 101; the worker's problem E3071). The log,
`<git common dir>/shuyi-crew/land/0135/1798078769-67036/checks.log`:

```
error: failed to remove file `…\.worktrees\0135\target\debug\shuyi-crew.exe`
Caused by:
  Access is denied. (os error 5)
```

The cause:

1. `shuyi-crew.ron` names `crew: target/debug/shuyi-crew`, so the
   installed program hands `land` to the worktree's own build (0115,
   `crates/shuyi-crew/src/handoff.rs`), which runs for the whole
   landing. A detached landing's supervisor runs the same file
   (`current_exe` in `detach.rs`).
2. `land` brings `main` in, then runs the project's checks. When `main`
   changed `crates/`, `cargo nextest run --workspace` compiles
   `shuyi-crew` again and must replace `target/debug/shuyi-crew.exe`.
3. Windows refuses to remove the last name of a program that is running.
   Cargo's build has two names (hard links) for one file, one in its
   build folder and one in `target/debug/`. It replaces the first, which
   Windows allows, and is then refused the second.

Step 3 was replayed on Nick's machine on 2026-12-23 with a copy of
`PING.EXE` under two names: the first name was removed, the second was
denied. With a third name made while it ran, both were removed and the
program ran on; the third could be removed once it ended.

The worker then has to merge `main` and rebuild by hand before landing
again. Any item whose merge of `main` touches what the program is built
from can hit it.

**The way: a second name, not a copy or another target folder.** While
it runs, `land` keeps one more hard link to its own program beside the
build. It takes no disk while the build is unchanged and no build time.
The others were weighed:

- *Checks in another target folder:* 0135's `target/` is 7 GB, so it is
  a second one per worktree and a cold build. A full test run with
  `CARGO_TARGET_DIR` outside the checkout also failed three tests, cause
  not found (E1854), and Shuyi Crew knows no cargo (`AGENTS.md` rule 4).
- *The hand-off runs a copy:* about 127 MB a landing. It would help only
  once a new `shuyi-crew` is installed, since the installed program does
  the handing, and never a build started directly
  (`cargo xtask crew --run land`).

The link is made by the build itself, so it works under the installed
0.3.0 too.

Builds on 0115 (the hand-off), 0142 (the detached landing) and 3704
(`land`). Searched: 0115's and 0143's completion notes don't have this
problem. 0138 changes which build a hook runs, not this.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/handoff.rs`, `crates/shuyi-crew/tests/land.rs`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `changelog/0209.md`

**In:**
- **`land` keeps a second name for its program.** On Windows, before the
  first step that changes the worktree, a `land` whose own program
  (`current_exe`) is the build `crew.path` names makes a hard link to it
  in the same folder, under a name no build writes and unique to the
  attempt. The same folder means the same volume, which a hard link
  needs. It holds however the build was started: handed off, directly,
  or under a detached landing's supervisor, which runs the same file.
- **Leftovers are swept.** A program can't remove its own last name
  while it runs, so each such `land` first removes the names earlier
  landings left in that folder, skipping any Windows still refuses. It
  matches only the names it makes. So, with no other landing running
  there, a worktree holds at most one left over.
- **A link that can't be made stops nothing.** `land` says so in one
  line on standard error, with the reason and `crew.build`, and goes on.
- Nothing is made in a project without `crew`, for the installed
  program, for the landing calls that run no checks (`land --detached`,
  `land --break`), or on other systems, which let a running program's
  file be removed.
- `docs/land.md` and `docs/shuyi-crew-ron.md` (*Its own build*) say it.

**Out (do not do):**
- A copy of the program, another target folder, or a retry of a failed
  check.
- `watch`, `mcp` and other long calls. One running from the build `land`
  runs from is covered by the same link; one still running from an older
  build is not the landing's own program.
- Which build a call is handed to (0138).

## Implementation steps

A suggested plan; say where order matters and why.

1. The guard test first, failing on Windows as 0135 did.
2. The link and the sweep, with the "am I the project's build" question
   answered by `handoff.rs`'s own `build_path` and `same_file`.
3. The docs and the changelog line.

## Acceptance criteria

- [x] On Windows, a landing run from the build `crew.path` names passes
      when its check replaces that build as cargo does: remove the
      build-folder name, write a new file there, remove the `crew.path`
      name, link it to the new file. The test fails without the link.
- [x] The same holds for `land --detach`, whose `detached-finish` has
      exit code 0.
- [x] A second landing in that worktree removes the first one's leftover
      name: one is left, not two. A file beside the build that `land`
      didn't make is untouched.
- [x] When the link can't be made, the landing goes on and standard
      error names the reason and `crew.build`.
- [x] A landing in a project without `crew` makes no link.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/land.rs`: a test for each criterion above.
  The project's `crew.path` is a copy of the test's `shuyi-crew` under
  two hard-linked names, started directly. The replacing check runs on
  every system; the assertions about the link are Windows only, which
  CI's `windows-latest` job runs. The first test is the `Guard:`.

**Estimated size:** about 200 lines, most of them tests.

## Completion notes

On Windows, `land` hard-links its own program beside the build as
`<build>.land-<seconds>-<pid>`, after it holds its lock and before its
rebase, so a queued landing makes none. It first removes the names earlier
landings left (`handoff::keep_name`). Which build is the project's is read
from the worktree's `shuyi-crew.ron` before the rebase, as the hand-off
read it.

- The build's folder must be one git ignores, or the link would show as a
  change of the worktree; `docs/land.md` says so.
- The changelog entry is `changelog/0209.md`, not `CHANGELOG.md` (0206).
- A landing started by a build from before this ticket still has no link:
  the first landing of an older branch can fail as 0135 did.

Guard: `a_landing_whose_check_replaces_its_own_program_lands_and_leaves_one_name`
and `a_detached_landing_whose_check_replaces_its_own_program_finishes_with_0`
(`crates/shuyi-crew/tests/land.rs`), run on Windows by CI; without the link
both failed with 0135's `Access is denied. (os error 5)`.

Follow-ups: none
