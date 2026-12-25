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

- [x] On a branch that wrote an exclusive resource another run holds,
      a commit of other paths is made, and so is a commit of that
      resource, with the wait journaled once (tests).
- [x] `land` still refuses that branch while the other run holds the
      resource unshared (a test).
- [x] After the holder shares it with that run, both commit and both
      land, the second after merging `main` (a test).
- [x] A run that doesn't hold a resource can't share it (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories and two worktrees.

## Progress

Done: the code, tests, docs, changelog and the completion notes below.
The last full run (1326 tests) had 4 failures, each a test that expected
the old refusal of a commit: one in `tests/deadline.rs`, one in
`tests/hook.rs`, two in `tests/work.rs`. All four are changed since and
pass on their own; doctests and `cargo deny check` passed in that run.

Next, in order:

1. The whole of rule 9 once more on this commit: no full run has passed
   yet, and clippy has not run on the last test changes. Then tick the
   last criterion.
2. `cargo xtask ticket done 0151`, commit, then the claim's push:
   `origin` has no branch of this ticket yet.
3. The report, `shuyi-crew land`, the pull request, its checks. The PR
   probably counts for one CodeRabbit review (rule 10): count its lines.

Learned: a commit of a held resource now also claims its free `path:`, so
two runs that both write it get a second overlap, on the path. Source
files here are partly CRLF: an exact replace has to allow for it.

## Completion notes

Done: `claim --staged` and the commit's hook refuse no commit for another
run's claim. They claim what is free, journal the rest as a `refused`
event (as before, one a holder) and say the wait once, while that event
is open. `land`'s check is unchanged but for sharing. `claim --share
<resource> --with <item> --ack R<n>` lets another open run of the clone
in, journaled as a new kind, `share`.

- An agent's own `claim <path>` and the check before an edit are refused
  as before, with new next steps: Scope names commits, and nothing is
  written yet there that could be lost. A share lifts both.
- Two things still refuse a commit: a claim that can't say what it
  claimed (a push that timed out, 0024) and an unanswered concern (3730).
- Who shares what is read from the journal, not from `claims.ron`: an
  older build in another worktree rewrites that file and would drop a new
  field, and a raised version would stop it.
- A run in another clone can't be let in: a claim's ref on `origin` names
  one holder. The ref stays the first holder's, and the other run's next
  claim pushes its own once that one lets go.
- With `--staged --json`, a commit that waits is `ok: true`, its `refused`
  listing what it waits for.
- Beyond `Touches:`: `live.rs` (the call), `address.rs` and `work.rs` (the
  `share` reaches the inbox of the run let in), `tests/live.rs`,
  `tests/deadline.rs`, `tests/land.rs`, `tests/work.rs`, `docs/land.md` and
  `docs/studio-hooks.md`.

Coordinated: told 0097, 0167 and 0220 before the first edit, and of the
files beyond `Touches:`; 3752 had no session handle.
Coordinated: 0167 (each adds its own lines to `address.rs` and `work.rs`;
no shared piece, so no order).

Follow-ups: none
