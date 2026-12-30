---
id: "0261"
title: "This repository's own `pr-state` and `pr-wait` commands go, and its courses run on what Shuyi Crew reads and hears by itself"
type: infra
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0255"]
nick_input: none
completed: 2026-12-30
---

# 0261 — This repository runs on the built-in watching

## Context

Nick asked on 2026-12-28 that Crew watch with "no project commands" (whole
in 0254; "I want it in 0.4.0."). This repository names `land.pr_state` and
`land.pr_wait` (0134), each a `cargo xtask tickets` command that does what
Crew now does by itself. As an override wins, this repository's own courses
would never run the default, and the next fault in it would be found in
Shuyi Engine first.

**Merged by Nick.** `land` never merges a change to `shuyi-crew.ron` (0131),
so this is apart from 0254 and 0255, which land without him. Nothing waits
on it but the release (0225), and it can leave that if he isn't back: it
changes no published crate.

**Side by side** with 0256 and 0257 once 0255 has landed.

## Nick input

None, but the merge: it changes `shuyi-crew.ron`.

## Scope

**Touches:** `shuyi-crew.ron`, `xtask/src/main.rs`, `xtask/src/tickets.rs`, `xtask/src/tickets/hosted.rs`, `xtask/src/tickets/hosted/tests.rs`, `docs/shuyi-crew-ron.md`

**In:**
- `land.pr_state` and `land.pr_wait` leave `shuyi-crew.ron`. `land.merge`,
  Nick's standing yes (0132), and `land.pr_ready` stay, and keep working
  as they do: 0254 lets the first go without `land.pr_state` on GitHub.
- `cargo xtask tickets pr-state` and `pr-wait` and their tests go where
  nothing names them any more. `landed`, `pr-ready` and `watch-own` stay:
  the reviewer's rules (`AGENTS.md` rule 10) are this repository's own, and
  `watch-own` is for a session with no conductor.
- `docs/shuyi-crew-ron.md` says what this repository names now.

**Out (do not do):**
- `land.pr_ready` and `land.merge`; Shuyi Engine's profile, which is moved
  with its pin.

## Implementation steps

1. Compare both on this repository's open pull requests before removing
   anything: the same state, draft and head.
2. Remove, and run one course's merge on the result.

## Acceptance criteria

- [ ] `shuyi-crew check` passes, and a real merge here is told within
      seconds, with the times in the completion notes.
- [ ] `land` still merges a green item by itself, on the reading it has now.
- [x] No unused command or test of the two is left.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None new: 0254's and 0255's cover the default.

**Estimated size:** small, mostly removal.

## Completion notes

**Done:**
- `shuyi-crew.ron` names no `land.pr_state` and no `land.pr_wait`;
  `land.pr_ready`, `land.merge` and `land.landed` are as they were.
- `cargo xtask tickets pr-state` and `pr-wait` are gone with their tests, and
  so is `stay_replaceable`, which only `pr-wait` used. Nothing else in the
  repository ran either: the other uses of the two names are of the config's
  fields, which other hosts still use.

**Compared before the removal**, 2026-12-30: for #227 and #231 both readings
said open and no draft; for #232 both said merged. The heads weren't compared:
neither command prints an open pull request's.

**Not shown yet, so not ticked:**
- *A real merge told within seconds.* `shuyi-crew check` passes, but no pull
  request merged here while this was worked. `shuyi-crew pr 0262 --wait` and
  `pr 0244 --wait` ran on this branch's `shuyi-crew.ron` meanwhile.
- *`land` merges a green item on its own reading.* `land` reads the opt-in from
  `main`, so it is first seen on the next item after this one merges. 0254's
  `land_merge_needs_no_pr_state_on_github_and_is_refused_elsewhere` covers it.

Follow-ups: none
