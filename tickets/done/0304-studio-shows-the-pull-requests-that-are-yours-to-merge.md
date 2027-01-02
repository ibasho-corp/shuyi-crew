---
id: "0304"
title: "Studio shows each pull request that is the user's to merge under Needs you, with one press that opens it"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2027-01-02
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

- [x] **With a main chat that says nothing**, a ready pull request that is the
      user's shows in "Needs you", with one notice (a test from the journal to
      what the pane draws).
- [x] One `land` merges by itself is never shown; one that turned red goes.
- [x] It is shown for a change of `shuyi-crew.ron`, for one with no item, and
      for any in a project with no `land.merge` (a test each).
- [x] With none, Studio draws as today.
- [x] A press opens the address, and only one on the repository's own host.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/status.rs` and `studio/tests/pane.test.tsx`.

**Estimated size:** medium.

## Completion notes

`status --pane` has `to_merge`, and Studio counts each in the "needs you"
pill, lists it as "Merge #253: <title>", a link to its page, and gives one
notice when it comes. `ready::to_merge` picks them, and `users_to_merge` in
the same file alone says whose the merge is.

- **`merge-held` has a new optional field, `user`**, so that no wording is
  parsed to tell a change of `shuyi-crew.ron`. One that an older `land` held
  isn't shown until `land` runs on it again.
- **A change the user has still to sign off isn't listed**: its own line has
  it. It comes once it is signed off.
- **One that only waits for GitHub to work out the merge stays listed**, or
  every other merge would take it away and bring a second notice.
- **The band lists three at most**, and the pane all. With no question
  waiting, the pill opens the pane.
- **The address is built from `origin`**, so it is always on its host. Studio
  links no address that isn't `https`.
- **A title that names a ticket, a branch or a file isn't drawn** (the pane's
  own rule), but the ticket number it starts with is only cut off.
- The reason (`why`) is in the answer and in the conductor's prose, and
  isn't drawn.
- How it looks in the app is for the sign-off: the tests see what is drawn,
  never the app's own colours of a link.

Follow-ups: 0319 (two tests of the size hook failed once on a busy machine, and
passed alone)
