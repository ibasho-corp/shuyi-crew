---
id: "0018"
title: "`plan` says when its inputs look wrong: an empty items output isn't silently \"none ready\", a conflicts answer with missing pairs warns, dead runs are named, and \"all running\" is said"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0013"]
nick_input: none
completed:
---

# 0018 — `plan` says when its inputs look wrong

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, failures
that look like success, and empty output with no note. 3732's loop runs
a course "until nothing is ready", so each of these can end an autopilot
with a clean end report.

- **An empty items output.** 0008 made the project's `items_none` line
  the explicit "none ready" answer, and scoped out guessing at none
  lines. But `run::items` still returns `Ok([])` for an empty output,
  and a test locks that in (`items("", Some(NONE)) == Ok(Vec::new())`).
  `plan` then prints "nothing is ready" and exits 0. A project that set
  `items_none` has said what "none" looks like, so an empty output from
  it (a command that now writes to stderr, a wrapper that drops output)
  is not a "none" answer. Without `items_none`, the empty case gets no
  note at all. This is a new bug, not 0008's fix failing: 0008 fixed the
  none line read as an item.
- **A partial conflicts answer.** `docs/shuyi-crew-ron.md` says a
  conflicts answer has "a row for each pair of the items given", and
  `wave::verdicts` keeps the rows it finds, silently. A pair with no row
  is planned on footprints alone, and `{"pairs": []}` reads as valid.
- **Dead runs counted as running.** `plan` reads open starts and claims
  under the lock with no liveness check; the sweep runs only in `claim`
  and `watch`. Without a watcher, a crashed worker whose worktree was
  removed keeps its item running, its slot and its resources in every
  plan, with no note.
- **"All running" prints nothing.** The planner drops ready items that
  are already running, so when every ready item runs, `wave::text`
  returns an empty string and exits 0, while an empty listing prints
  "nothing is ready".

## Nick input

None.

## Scope

**In:**
- With `items_none` set, an empty items output is an error naming the
  command and the expected none line. Without it, `items` and `plan`
  print a stderr note that an empty output was read as no item.
- After reading the conflicts answer, `plan` warns on stderr naming the
  command, the count and the first few planned pairs with no row.
  `docs/shuyi-crew-ron.md` says a missing row means footprints alone.
  It becomes an error only after the engine's profile is checked to
  answer every pair (a ticket of its own then).
- `plan` checks each live run's branch and worktree read-only (with
  0013's probes) and, for a gone run, warns naming the run and what is
  gone, with "`shuyi-crew watch --once` lets go of it". It doesn't
  sweep: `plan` stays a reader. `docs/shuyi-crew-ron.md`'s "How plan
  reads them" says so.
- In text mode, `plan` prints "nothing to start: N running (ids)" when
  every ready item runs. `plan/v1` JSON is unchanged.

**Out (do not do):**
- Guessing at a project's none lines (0008's Out still holds).

## Implementation steps

A suggested plan.

1. `run::items`'s empty case and its test.
2. The conflicts warning.
3. The liveness warning.
4. The "nothing to start" line.

## Acceptance criteria

- [ ] An empty items output with `items_none` set is an error naming the
      command and the none line; without it, a stderr note; the old
      assertion is changed.
- [ ] Two ids and an empty pairs list give the conflicts warning.
- [ ] A fixture run whose worktree is gone is named in a `plan` warning,
      and the journal is unchanged.
- [ ] With every ready item running, text `plan` prints the "nothing to
      start" line; JSON is unchanged.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `items` on empty output, with and without `items_none`; the
  missing-pair warning; the text line.
- Integration: `plan` with a removed worktree; `plan` on an empty items
  command.

## Completion notes
