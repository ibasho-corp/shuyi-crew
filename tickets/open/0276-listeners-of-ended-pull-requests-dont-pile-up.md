---
id: "0276"
title: "Live listeners of merged and closed pull requests no longer fill the account's limit: Shuyi Crew deletes each one of this repository by what GitHub says of its pull request, whoever made it"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0276 — Listeners of ended pull requests don't pile up

## Context

Nick, 2026-12-30, on another chat's message that GitHub's limit on live
listeners was reached: "figure out how to handle this better".

**What happened.** `gh event listen` makes a subscription, which GitHub
keeps for 24 hours, also after the pull request ended and the listener is
gone. An account may have 100, shared by every chat, project and clone. That
day all 100 were taken, about 67 by pull requests already merged or closed,
93 of them Shuyi Engine's. Crew then read #241 every 15 s and said so, as
0255 has it: slower, and nothing lost.

**Who made them**, by the account's list, the running processes and the
code:

| Event types | Made by | Deleted by |
|---|---|---|
| 6 | a project's own `land.pr_wait`: `cargo xtask tickets pr-wait`, here until 0261 merged that day at 18:11 UTC, in the engine still | nobody |
| 1, `state.changed` | a script a conductor wrote, and `watch-own` | nobody |
| 2, with `review.submitted` | most likely an agent that followed the hint `gh pr view` prints, which names those two | nobody |
| 4, or 6 with `land.pr_ready` named | Crew's own listener (`listen.rs`, 0255) | Crew, where it noted it |

**Why 0255's deletion didn't help.** `Listen::tidy` deletes only what
`subscriptions.json` names, and it names only a subscription that wasn't
there before Crew's listener started (`before`, `noted`).
- What `pr-wait` left has the very types Crew listens for here. `gh` reuses
  a subscription of the same pull request and types, so Crew's listener
  made none, and the one it used counted as another's.
- With `land.pr_wait` named, as in the engine, Crew starts no listener and
  notes nothing, so nothing is ever deleted.
- By the code, two more ways leave one for good, neither seen that day: a
  watcher killed after its listener subscribed and before it noted (the
  next one's `before` has it), and one whose first look didn't list it
  (`noted` ends well with nothing found, and doesn't look again).

The `[]` in this clone's `subscriptions.json` was the refused listener of
#241: there was nothing to note. So noting better isn't the fix. Whether a
subscription is of use is GitHub's to say: its pull request is open or it
isn't.

**It holds 0.4.0**, which turns live watching on for every project on
GitHub: without this the feature takes itself down on a day of many merges.
So `change: feature` (`tickets/README.md`, *Releases*).

**Side by side** with 0257 (#241), which changes one unrelated line of
`listen.rs`, and with 0258, which touches `hosted.rs`, `live.rs` and
`tests/hosted.rs`: the second to land merges the other in. 0259 tells
conductors to write no listener of their own; 0277 has `watch-own` stop
making its own.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/listen.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/on_github/mod.rs`, `docs/live-state.md`, `changelog/0276.md`

**In:**
- **The rule.** A subscription is deleted when its pull request is of this
  repository (`origin` on `github.com`, any case) and GitHub says now that
  it merged or closed at least 2 minutes ago (`Pr::ended_at`). Whoever made
  it, and whatever its types.
  - Never one of an open pull request, of another repository, or of a pull
    request that couldn't be read.
  - The 2 minutes are for a listener that is just printing the merge, or
    reconnecting: its reader gets the event first.
  - A closed pull request can be reopened. The state is read right before
    the deletion, and a watcher gives a reopened one a new listener, as it
    does any open one.
- **When.** As a watcher starts; once the 2 minutes of a pull request that
  ended while it watched are over; and when a start is refused for the
  limit, before that start is tried once more, as today.
- **Also where the project names `land.pr_wait` or `land.pr_state`** and
  `origin` is on GitHub: that is where most of them came from. Without a
  `gh` that is signed in and has `event subscription`, nothing is done and
  nothing is said.
- **It delays no wake**: one list and one read of all the pull requests in
  it, then deletions for a few seconds at most a look, the rest at the next
  one. A deletion that fails or finds none is no error.
- **The noting goes**: `Pending`, `before`, `own`, `note`, `noted`,
  `finish`, `Subscription` and `subscriptions.json`, with what only they
  need. An old file in the store is ignored.
- `docs/live-state.md` says the new rule where it said "never another's".

**Out (do not do):**
- Keeping some of the limit free for others, or choosing which pull requests
  to hear near it. Once the ended ones go, only open pull requests count, at
  most 32 a watcher (0255), and past the limit Crew reads instead. A ticket
  may add it when the limit is reached with open ones alone.
- Closing doubles of an open pull request: someone may be reading each.
- `watch-own` and `pr <item> --wait` (0277, 0258); the engine's own
  `land.pr_wait`, which goes when its pin moves.
- Any subscription made or deleted on GitHub to try this out. The stand-in
  `gh` serves the tests; the real check below only watches Crew's own work.

## Implementation steps

1. The guard first, on the stand-in: it fails on `main`.
2. The new `tidy`, by number: `github.rs` reads several numbers in one call
   already (`read_with`).
3. Take out the noting and the tests that hold only it.

## Acceptance criteria

- [ ] Over several watchers, one of them killed hard right after its
      listener subscribed, and one with a subscription already there that
      `gh` reuses, none of an ended pull request is left once the next
      watcher has started and the 2 minutes are over (the guard).
- [ ] The same where the project names `land.pr_state` and `land.pr_wait`,
      whose stand-in leaves its subscription behind.
- [ ] At the limit, another's subscription of an ended pull request goes and
      the refused listener attaches, with no `watching` event.
- [ ] Kept: one of an open pull request, of another repository, of a pull
      request that ended a minute ago, and of one GitHub didn't answer for
      (a test each).
- [ ] A pull request closed and reopened is heard live again (a test).
- [ ] A list or a deletion that hangs holds up no merge: the tests of 0255
      still pass.
- [ ] With this build, a watcher of this clone leaves no subscription of an
      ended pull request of this repository in `gh event subscription list
      --limit 200`: the counts before and after are in the completion notes.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above, in `tests/hosted.rs` on the stand-in. Ages come from the
  stand-in's `mergedAt` and `closedAt`, so none waits 2 minutes.

**Estimated size:** medium; `listen.rs` gets shorter.

## Completion notes

*(Filled in by the session that completes the ticket.)*
