---
id: "0241"
title: "A chat that waits for the person is woken by a peer's message about a file it announced itself, not only about its ticket's planned files"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: ["0097"]
nick_input: none
completed:
---

# 0241 — The hold knows the announced files

## Context

While a worker's chat waits for the person, Studio keeps a peer's
`[shuyi-intent]` for the chat's next turn when its files can't meet the
run's own (0097, `canHold` in `studio/hooks/register.tsx`). It reads the
run's own files from `shuyi-crew announce <item> --json`, called with no
`--file`: the ticket's footprint. A file the worker announced beyond that
(`announce --file`) is stored nowhere, so a peer's message about it is kept
too. Nothing is lost, as the next prompt carries it and the commit guard
still stands, but the peer's answer waits for the person. The list is also
read once and kept.

Found by the review of 0097's pull request (#200).

**Ready on landing:** 0097's pull request writes this ticket and finishes
its only blocker.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/tests/announce.rs`, `studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`

**In:**
- `announce <item> --json` names the files the run announced before and
  those it claimed or changed, beside its footprint.
- The mod asks again when the run's files may have changed, never once for
  good.

**Out (do not do):**
- Holding any other kind of message.

## Implementation steps

1. Decide where the announced files are kept: the journal's `intent` of
   `say` (3730) may hold them already.
2. The answer, then the mod.

## Acceptance criteria

- [ ] An intent that names a file the waiting run announced with `--file`
      wakes its chat; one that meets none of its files still waits.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `crates/shuyi-crew/tests/announce.rs` and `studio/tests/pane.test.tsx`:
  the two cases above.

## Completion notes

*(Filled in by the session that completes the ticket.)*
