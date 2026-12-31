---
id: "0260"
title: "Shuyi Studio shows one short line when a pull request of the course isn't watched live, and nothing when all are"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0257"]
nick_input: sign-off
completed: 2026-12-31
---

# 0260 — Studio says when a pull request isn't watched

## Context

From Nick's request of 2026-12-28 (whole in 0254; "I want it in 0.4.0."):

> `step`, `status` and `status --pane` name any open pull request of the
> course that is not being watched live, and why.

0257 puts it in `status --pane --json` as `unwatched`. Nick sees that only
if Studio draws it. He is away and will look at Studio's changes later, so
it is a ticket of its own: none of 0254 to 0259 waits on it. Only the
release (0225) does, and it is the first of the eight to leave 0.4.0 if
his look would hold the release.

**Side by side** with 0258 and 0259. 0227 (pull request #226, open on
2026-12-28) changes the same files: start from a `main` that has it.

## Nick input

**Sign-off:** the line below in Studio, with one pull request not watched
and with three, and Studio with all of them watched, which must look as it
does today. Say whether the words are right and whether the line is in
the right place.

## Scope

**Touches:** `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/types/index.d.ts`, `studio/tests/fixtures.ts`, `studio/tests/pane.test.tsx`, `studio/README.md`, `docs/studio-plugins.md`, `docs/status.md`, `docs/live-state.md`, `changelog/0260.md`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/scope.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/hosted.rs`

**In:**
- **One line in the pane, only when something isn't watched**: "Not watched
  live: #12", with more than three "Not watched live: 5 pull requests". The
  reason, in Crew's words, is its tooltip. It offers nothing to press.
- **Only past five minutes** (after Nick's look of 2026-12-30: "an ok
  feature if it presents info of a real problem"): one that has gone
  unwatched for more than five minutes, never the short gap between two
  watchers. `status --pane --json` says since when, from what the store
  keeps, and Studio only compares. What `step`, `status` and the `Stop` hook
  say stays as it is, at once.
- Nothing is drawn when all are watched, with no course, or from a Crew
  that doesn't send the field.
- It takes no room from the map when it isn't there, and stays on one row
  in the narrowest pane.
- The band stays as it is: the conductor puts this right by itself, so it
  isn't one of the user's "Needs you".

**Out (do not do):**
- A list of watched pull requests, a count of listeners, a sound or a
  toast.

## Implementation steps

1. The field in the model, then the line and its tests.
2. Show it to Nick in the pane (0166's preview), and wait for his yes.

## Acceptance criteria

- [x] One, three and five pull requests not watched draw the line as above,
      and none draws nothing (a test each).
- [x] An older Crew's answer, without the field, draws as today, and so does
      one that doesn't say since when.
- [x] Five minutes or less unwatched draws nothing, more draws the line, for
      each reason Crew gives.
- [ ] Nick has seen it and said yes. (`shuyi-crew land` shows it to him
      once the checks are green, and merges nothing before his yes.)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/pane.test.tsx`.

**Estimated size:** small, about 60 lines of code.

## Completion notes

The pane has the line under the map and its legend, dim, on one row, and in
the terminal's pane under its groups. Its reason shows on hover, in a card
that opens upward: a hidden Box is painted only over what is drawn before
it, so one at the pane's top would open under the map.

Choices past the Scope's words: a pull request with no number yet, and
numbers that don't fit the row, are said as a count ("1 pull request"), so
no number is ever cut; and where the reasons differ, the card names each
one's pull requests.

The card's drawing in the app itself is for Nick's look: the tests hold its
place and its words, not its pixels.

Since when is kept in the watcher's record, handed from one watcher to the
next, as the gap between two is just what mustn't be said; its docs are in
`docs/status.md` and `docs/live-state.md`. Studio counts to when it asked
Crew, not to now: Crew is asked again only once a minute while the journal
rests, and a watcher may have started since, so the line comes up to a minute
late. The chat that conducts is noted only when it changes, as the note's own
time says since when it does.

Nick looked at the line before the five minutes were added; its words, place
and hover card are as he saw them. The main chat records his sign-off.

Coordinated: no peers before the first edit; 0276 landed first (merged
046a472d), this second: `store.rs`, `hosted.rs`, `tests/hosted.rs` and
`docs/live-state.md`.

Follow-ups: none
