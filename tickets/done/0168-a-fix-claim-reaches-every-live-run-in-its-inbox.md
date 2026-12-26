---
id: "0168"
title: "A fix claim reaches every live run in its inbox, and every run that starts while it is open"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["3730"]
nick_input: none
completed: 2026-12-26
---

# 0168 — A fix claim reaches every live run in its inbox

## Context

0084 (done) gives a red `main` one owner: `shuyi-crew fix claim`,
`release` and `wontfix` keep their state in refs, read by `fix who`.
3730 (done) journals what runs say to each other and computes who
reads each event. Its "either order with 0084" paragraph asked for a
`fix { key, check, owner, state }` event for each claim and release of
`shuyi-crew fix`, addressed to every live run and to every run that
starts while the claim is open (a claim is a standing fact, so a run
that starts later reads it in its inbox too). That is `fix_cmd.rs`'s
code, outside 3730's `Touches:` line, so 3730 left it here.

**Ready on landing:** it needs only 3730's journal kinds and
addressing, which land with 3730.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/fix_cmd.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/address.rs`, `docs/fix.md`, `docs/messages.md`, `crates/shuyi-crew/tests/fix.rs`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/status.rs`, `docs/live-state.md`, `changelog/0168.md`

**In:**
- A journal kind `fix { key, check, owner, state }` (`claimed`,
  `released`, `wontfix`), written by each `fix claim`, `fix release` and
  `fix wontfix` in this clone, a new minor version of the schema.
- Addressing: a `fix` event reaches every live run, and an open claim's
  last `fix` event reaches a run that starts after it too (the one
  exception to "an event written before a run started never reaches
  it"), only while the claim still stands: addressing reads its
  standing as `fix who` does when it delivers it, so a claim released,
  or stale without a release (its pull request closed unmerged, or two
  hours with no pull request or push, `docs/fix.md`), reaches no run
  that starts afterwards.
- The inbox line names the check, the owner and the state.

**Out (do not do):**
- The engine's `cargo xtask fix` events: the engine never writes this
  journal (3730's Context).
- Messages between clones: a fix claimed in another clone has no event
  here.

## Implementation steps

1. The kind, its schema entry and version note.
2. The writes in `fix_cmd.rs`.
3. The addressing rule and its unit test, then the inbox line.

## Acceptance criteria

- [x] A run live when another claims a fix reads it in its inbox; a run
      started afterwards reads it too while it is open, and not once it
      is released or has gone stale.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the addressing of a `fix` event, open and released.
- Integration: two runs and a fix claim, in `crates/shuyi-crew/tests/fix.rs`.

## Completion notes

`fix claim` and `fix release` journal a `fix` event once the ref is
written; every live run reads it, and a run that starts later reads a
check's last claim while `fix who`'s standing says it is open.

- **The third state is `gave-up`, not `wontfix`.** 0084 shipped no `fix
  wontfix`: its other end of a claim is `fix release --gave-up`, which
  leaves the check for the next session to claim. "wontfix" would tell a
  reader the opposite.
- **The conductor hears none.** It is no run, and it starts at the
  journal's first event, so it would read every past claim.
- **The standing is read lazily.** It asks the remote and the pull
  request's host, so a command does it only for an earlier claim the run
  hasn't read, once a call. The pane asks no remote, so its counts leave
  such a claim out; `inbox` and `status` count it.

Follow-ups: none
