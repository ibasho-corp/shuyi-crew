---
id: "0108"
title: Shuyi Studio's mod passes Claude Code's checker with no error, every hook registered at the top of `register`, and still does nothing in a repository without a `shuyi-crew.ron`
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0108 — Shuyi Studio's mod passes the checker

## Context

Found in 0102's sign-off demos (`D:\shuyi-crew-demo-0102`, then
`D:\shuyi-crew-demo-0102-2`). Nick loaded `studio-preview/` (a copy of
`studio/` that calls the demo's own `bin/shuyi-crew.exe`) as a session
mod. Both times the session said that Claude Code's mod checker refuses
`hooks/register.tsx`, and `/studio` then opened the pane anyway. Nick
wants the error gone.

The cause: `register` hooks only `session.start`, and that hook's body
registers every other hook (`command.run` for `/studio`,
`turn.complete`, `tool.call`, the `ToolUse`, `AbovePrompt` and `Pane`
renders, `ui.message`). Each nested hook declares `$`, `e` and `next`
again, and the checker refuses a hook parameter declared again
(shadowed): `"next" (the continuation) is declared again (shadowed);
rename the inner binding`. Some builds' checkers say so and others
don't. The `claude` on Nick's PATH (2.1.291) refuses `main` today; CI's
pin (2.1.345) and the app's bundled 2.1.352 and 2.1.353 pass it. So CI
never saw it, and every studio session since 0046 has met it (0080,
0086, 0089, 0098, 0099 and 0103's sessions all hit it).

The nesting was there for the fail-open rule (`AGENTS.md` rule 6): in a
repository without a `shuyi-crew.ron`, nothing but `session.start` was
ever hooked. The same rule holds with every hook registered at once, as
long as each hook does nothing until `session.start` has found the
root.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- Register every hook at the top level of `register()`. `session.start`
  only finds what it learns (the root with its `shuyi-crew.ron`, whether
  `shuyi-crew` runs, the versions), records it in module state and the
  `cli` atom, registers `/studio` and starts the timer.
- Every other hook hands the event on unchanged (`next(e)`) until that
  state says Studio is active in this repository: `command.run` /studio,
  `turn.complete`, `tool.call` (and only where `shuyi-crew` runs, as
  today), the `ToolUse`, `AbovePrompt` and `Pane` renders, and the
  knob's `ui.message`, which answers `{}` as today.
- The comment at the top of `register.tsx` says how it fails open now.
- A plugin test: in a repository without a `shuyi-crew.ron`, no hook
  does anything. `/studio` isn't registered, the end of a turn runs no
  `shuyi-crew`, a refused edit runs no `claim --check` and draws no row,
  a knob's drop says nothing, and the pane and band draw nothing.
- The guard (`AGENTS.md` rule 14): a test that fails when a hook is
  registered anywhere but at the top of `register`, whatever the checker
  of CI's pin says.

**Out (do not do):**
- Moving CI's pinned Claude Code, or the plugin's `engines`.
- Any change to what the pane draws or says.

## Implementation steps

1. Module state `active: Cli | null`, set once in `session.start` when
   the root is found; every hook's first line hands on while it's null.
2. Move each nested `on(...)` out to the body of `register`, gated.
3. The fail-open test in `pane.test.tsx`; the guard in `hook.rs`, beside
   the other checks of `studio/`.
4. `claude plugin validate --strict studio` with the PATH's `claude` and
   CI's pin: no error from either.

## Acceptance criteria

- [x] `claude plugin validate studio` reports no error with the PATH's
      2.1.291 (which refuses `main`), and `--strict` passes with 2.1.345
      (CI's pin) and 2.1.353.
- [x] Every hook is registered at the top level of `register()`, and a
      test fails if one is registered inside another.
- [x] In a repository without a `shuyi-crew.ron` no hook does anything
      (tested), and `studio/tests/` passes.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/pane.test.tsx`: in a repository without a
  `shuyi-crew.ron`, no `/studio`, no `shuyi-crew` run on a turn's end or
  a refused edit, no row, no words for a knob's drop, nothing drawn.
- `crates/shuyi-crew/tests/hook.rs`: every `on(` of
  `studio/hooks/register.tsx` is a statement of `register`'s own body.

## Completion notes

Every hook is now registered in `register`'s own body. `session.start`
records what it finds in module state (`active`, the `Cli` it also
writes to the `cli` atom), registers `/studio` and starts the timer.
Every other hook hands its event on untouched while `active` is null:
`command.run` returns `next(e)`, `turn.complete` and `tool.call` act only
where `shuyi-crew` runs, as before, and the `ToolUse`, `AbovePrompt` and
`Pane` renders return `next(e)`. The knob's `ui.message` answers `{}`.
The `Pane` hook now takes `next` for that.
A flag set before `session.start`'s awaits keeps a second start from
opening a second timer, as the old `isOpen` did.

**The checkers.** Only some builds refuse the nesting: the `claude` on
Nick's PATH (2.1.291) refuses `main`, while CI's pin (2.1.345) and the
app's bundled 2.1.352 and 2.1.353 pass it. All three pass this branch,
and 2.1.291 says only that it doesn't know the manifest's `engines` and
`network` fields, as it does on `main`. Those are warnings, not the
refusal, and the newer builds know both. The plugin tests ran on 2.1.345
and 2.1.353 (46 pass). 2.1.291 can't run them, as 0103 found.

**The knob in the fail-open test.** The test kit has no call that posts
a `ui.message` by itself: a drop comes only from the knob's region on
the pane. So the test checks that no region is drawn there. The hook's
own gate stays as a second line of defence.

Guard: `the_studio_mod_registers_every_hook_at_the_top_of_register` in
`crates/shuyi-crew/tests/hook.rs` fails when a line of `studio/hooks/`
registers a hook anywhere but at the top of `register` (checked against
`main`'s `register.tsx`: it fails there). The new plugin test fails when
a hook acts without a `shuyi-crew.ron`: checked by dropping the gates on
`/studio` and `tool.call`.

Coordinated: told 0105 (`local_190754fb-a7c0-479a-b078-924fce5af2fe`) and 0102 (`local_345a2157-a450-4312-a155-ab4113270c96`) before the first edit; 0099 and 0103 had landed on `main` before the start, so this branch is built on them

Follow-ups: none.
