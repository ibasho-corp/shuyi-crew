---
id: "0304"
title: "Studio shows each pull request that is the user's to merge under Needs you, with one press that opens it"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: sign-off
completed:
---

# 0304 — Studio shows each pull request that is the user's to merge under Needs you, with one press that opens it

## Context

**Last of 0296 to 0304**, as it adds something new. A pull request that `land`
leaves to Nick is told to the main chat once, which is to tell him. If it
doesn't, or its line has scrolled away, he finds out by asking.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What is his to merge** (`AGENTS.md` rule 1): a change of `shuyi-crew.ron`, a
pull request with no item, and, in a project with no `land.merge`, every one.
Crew knows each: `land` writes `merge-held` with why, the course's list has
the ones with no item (0256), and the watcher journals each verdict.

**What exists.** "Needs you" in Studio counts questions and changes to look at.
No pull request is ever in it.

0295 has the main chat told in words that need no skill. That stays: this is
the same fact where he can see it with no chat in between.

A new thing Studio shows, so it is a feature, for 0.5.0.

**Ready on landing:** nothing has to come before it.

## Nick input

**Sign-off:** look at Studio with one pull request that is yours to merge, and
with three. Say whether the words and the place are right, and whether one
notice for each is too much.

## Scope

**Touches:** `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/status.rs`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/types/index.d.ts`, `studio/tests/fixtures.ts`, `studio/tests/pane.test.tsx`, `studio/skills/conduct/SKILL.md`, `xtask/tests/skills.rs`, `docs/status.md`, `docs/studio-plugins.md`, `changelog/0304.md`

**In:**
- **`status --pane`** gains one optional field: the open pull requests of the
  course that are `ready` and the user's to merge, each with number, title,
  address and why it is theirs. It reads the journal and the watcher's record,
  never the network. A Studio of today ignores it.
- **Studio counts them in "Needs you"** and lists each there: "Merge #253:
  <title>", and a press opens it in the browser. One notice when one comes, as
  for a question.
- **It goes by itself** once it merged, closed or is no longer ready.
- **One that waits**, a draft or one that needs a fix is never shown.
- The words reuse "Needs you" and stay short.
- The skill's lines that have the main chat tell the user a pull request is
  his to merge go, for a harness where Studio draws.

**Out (do not do):**
- Merging from Studio.
- Pull requests of other chats.
- Codex and Grok Build.

## Implementation steps

1. The field, with who merges decided in one function of Crew.
2. The drawing, then the sign-off by `land`'s own preview.

## Acceptance criteria

- [ ] **With a main chat that says nothing**, a ready pull request that is the
      user's shows in "Needs you", with one notice (a test from the journal to
      what the pane draws).
- [ ] One `land` merges by itself is never shown; one that turned red goes.
- [ ] It is shown for a change of `shuyi-crew.ron`, for one with no item, and
      for any in a project with no `land.merge` (a test each).
- [ ] With none, Studio draws as today.
- [ ] A press opens the address, and only one on the repository's own host.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/status.rs` and `studio/tests/pane.test.tsx`.

**Estimated size:** medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
