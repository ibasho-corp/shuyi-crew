---
id: "0108"
title: Shuyi Studio's mod passes Claude Code's checker with no error, every hook registered at the top of `register`, and still does nothing in a repository without a `shuyi-crew.ron`
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] `claude plugin validate --strict studio` reports no error with the
      PATH's 2.1.291 (which refuses `main`), or with 2.1.345 (CI's pin)
      and 2.1.353.
- [ ] Every hook is registered at the top level of `register()`, and a
      test fails if one is registered inside another.
- [ ] In a repository without a `shuyi-crew.ron` no hook does anything
      (tested), and `studio/tests/` passes.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/pane.test.tsx`: in a repository without a
  `shuyi-crew.ron`, no `/studio`, no `shuyi-crew` run on a turn's end or
  a refused edit, no row, no words for a knob's drop, nothing drawn.
- `crates/shuyi-crew/tests/hook.rs`: every `on(` of
  `studio/hooks/register.tsx` is a statement of `register`'s own body.

## Completion notes

*(Filled in by the session that completes the ticket.)*
