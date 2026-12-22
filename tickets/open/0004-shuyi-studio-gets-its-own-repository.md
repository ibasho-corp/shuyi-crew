---
id: "0004"
title: "Parked: Shuyi Studio moves from studio/ to its own repository, ibasho-corp/shuyi-studio"
type: infra
milestone: Later
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: blocked
blocked_by: []
nick_input: setup
completed:
---

# 0004 — Parked: Shuyi Studio moves to its own repository

**Parked:** until Shuyi Studio's release cadence or its contributors
pull apart from Shuyi Crew's, and Nick unparks it.

## Context

Nick, 2026-12-03 (Shuyi Engine's `docs/decisions.md`, *the orchestrator
and the studio's mod leave the engine*): "for now it can be one new
repo, but later would like to see them get their own repos since they
don't need to be tightly coupled." Shuyi Studio lives in `studio/` of
this repository until then.

## Nick input

**Setup:** create `ibasho-corp/shuyi-studio`, public and empty, as
`ibasho-corp/shuyi-crew` was made (`engine#3757`'s steps).

## Scope

**Touches:** `studio/`, `README.md`

**In:**
- `studio/` moves to `ibasho-corp/shuyi-studio` with its history
  (`git filter-repo --subdirectory-filter studio`, or the like), with the
  licenses, a README with *Who owns it* and *The name* as this one's,
  and an `AGENTS.md` of its own carrying the rules that apply to it
  (fails open, knows no engine).
- The studio's open tickets move with it, keeping their ids.
- This repository's `studio/` is replaced by a line in `README.md`
  pointing there.

**Out (do not do):**
- Any change to the mod's behaviour.

## Implementation steps

1. Wait for Nick's repository.
2. Move the folder with its history, and its tickets.
3. Remove it here, and point to it.

## Acceptance criteria

- [ ] `ibasho-corp/shuyi-studio`'s `main` holds the mod with its history,
      and its CI passes.
- [ ] No `studio/` here; the README links the new repository.

## Tests required

- Its CI's first run passes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
