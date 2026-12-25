---
id: "0151"
title: "An exclusive claim another run holds stops a landing, not a local commit: a run that needs the journal's schema can still commit its work, and two runs that agreed an additive edit can share the resource"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0151 — An exclusive claim holds a landing, not a commit

## Context

The journal's event kinds and their schema are one exclusive resource,
`journal-schema` (`store.rs`, `schemas/journal-event.v1.json`; 0016,
[`docs/live-state.md`](../../docs/live-state.md)). The claim hook
refuses a `git commit` on a branch that writes it while another run
holds it.

In the course "Finish 0.3.0" (2026-12-20) 0042, 0120, 0121 and 0048 ran
at once, and three of them add a journal kind or a field. What happened:

- 0120's branch had changed `store.rs` in an earlier commit, so the
  hook refused **every** commit of that branch while 0042 held
  `journal-schema` (journal events E1005 and E1011), a commit that
  staged neither file included, a WIP commit included. Unstaging the
  two paths, the refusal's first next step, did not help.
- 0120's worker went on for hours with about 1,000 lines uncommitted in
  a worktree with a merge in progress, and was replaced by a fresh
  worker meanwhile: a hand-over with nothing committed, where one wrong
  git command loses the work.
- 0042 and 0120 had agreed their edits by message (each adds its own
  kind; additive on both sides) and the order they land in. The claim
  knows no agreement: the only tools were the holder's plain `release`
  (which unprotects it) or the wait.
- The holder cannot land while the waiter holds the resource either:
  0042 asked 0120 to release its own claim again before 0042's `land`.

0145 fixes a different cause of the same refusal (a merge of
`main` claiming every path `main` changed). This ticket is the claim
itself.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/refused.rs`, `docs/live-state.md`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- **A local commit is never lost to a claim.** A commit that writes an
  exclusive resource another run holds is made; the hook says, once per
  resource and holder, that the branch now waits on that run to land
  (the `refused` event as today, or a kind of its own), and what that
  means: it can't land before the holder does. What holds is the
  landing: `land`'s claim check, which stays as it is.
- **A commit that writes none of it is never refused**, whatever the
  branch changed before.
- **Sharing by agreement.** The holder can let a named run in:
  a call of its own (say `shuyi-crew claim --share <resource> --with
  <item>`), journaled, after which both hold the resource and neither's
  commit nor landing is refused for the other's hold; the second to
  land merges `main` as for any overlap. Only the holder shares, and it
  can share only what it holds.
- The refusal's next steps, `docs/live-state.md` and `work-ticket`
  step 3 say the above; `release --holder --force` stays the user's.

**Out (do not do):**
- Which resources are exclusive, and how a path maps to one.
- The merge of `main` claiming every path: 0145.
- The watcher's overlap events (0126).

## Implementation steps

1. Tests of today's refusals first, so what changes is seen.
2. The commit path, then sharing, then the words.

## Acceptance criteria

- [ ] On a branch that wrote an exclusive resource another run holds,
      a commit of other paths is made, and so is a commit of that
      resource, with the wait journaled once (tests).
- [ ] `land` still refuses that branch while the other run holds the
      resource unshared (a test).
- [ ] After the holder shares it with that run, both commit and both
      land, the second after merging `main` (a test).
- [ ] A run that doesn't hold a resource can't share it (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories and two worktrees.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
