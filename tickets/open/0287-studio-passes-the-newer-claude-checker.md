---
id: "0287"
title: "`claude plugin validate --strict studio` passes on the Claude Code people run: four type errors its newer checker finds in Studio and its tests are fixed, and CI uses that checker"
type: bug
milestone: "0.4.2"
model: sonnet-5.6 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0287 — Studio passes the newer Claude Code's checker

## Context

Found during the 0.4.0 course and run again on `main` at 17417bac,
2026-12-31. With Claude Code 2.1.353, `claude plugin validate --strict
studio` exits 1 with four warnings, all of types:

| Where | What |
|---|---|
| `studio/hooks/map.ts` 282:36 (`badgeWidth`) | TS2532: `pills[0]` is possibly undefined |
| `studio/tests/notices.test.tsx` 429:43 | TS2322: `LetThrough[]` isn't a list whose `why` is only `"too-slow"` |
| `studio/tests/pane.test.tsx` 1687:65 and 1688:22 | TS7006: parameter `b` has an implicit `any` |

None is a fault a user meets: `badgeWidth` looks at the length first.

CI runs the same command and is green, because it installs Claude Code
2.1.345 (`.github/workflows/ci.yml`). It is the second time an older or newer
checker than CI's found what CI couldn't (0108 was the first), so fixing the
four alone would leave the next ones unseen.

**A cheaper model:** four small type fixes and a pin.

## Nick input

**Sign-off:** the studio pane looks as before. Only a type in `map.ts` changes,
but a change to a file Studio draws with always waits for his yes (0132).

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/tests/notices.test.tsx`, `studio/tests/pane.test.tsx`, `.github/workflows/ci.yml`

**In:**
- The four errors fixed in the types, with no `any` and no ignore comment. Nothing drawn changes.
- CI's Claude Code moves to a version that reports them, 2.1.353 or later:
  the newest published on the day, if Studio's tests pass on it.
- Whatever else that version reports in `studio/`.

**Out (do not do):**
- `engines.claude-code` in the plugin (`>=2.1.345`): the oldest build Studio
  runs on doesn't change.
- Following each new release by itself.

## Implementation steps

A suggested plan.

1. The pin first, on the branch, to see CI fail on the four.
2. The fixes.

## Acceptance criteria

- [ ] With CI's new pin, `claude plugin validate --strict studio` and
      `claude plugin validate --strict .` exit 0, and `claude plugin test
      studio` passes.
- [ ] The new pin reports the four errors on the code before the fix (the run
      named in the completion notes).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None new: CI's `validate --strict` at the new pin is the guard.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
