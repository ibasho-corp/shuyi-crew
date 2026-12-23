---
id: "0185"
title: "One command says in one line whether a run's pull request can be merged (ready, waiting on what, or needs what fix), the conductor says a PR is ready only on that verdict, taken right before saying it, and it hears a change of the verdict as one line"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0185 — One line says whether a run's PR can merge

## Context

2026-12-21: the conductor told Nick that PR #140 was ready to merge
(all checks green, mergeable) while its worker was still running.
Minutes later the worker asked for a CodeRabbit review, which showed
as a pending commit status, and the conductor went on asking Nick to
merge. Nick had to correct it:

> 140 is waiting for a coderabbit review

> we should ensure this info is surfaced to u in a context minimal way
> just so I don't manually have to correct u again.....

He had also said that memory is not a guardrail: it must be built in.
"Ready" was the conductor's own reading of the checks, taken once, and
nothing told it that the answer had changed.

**Builds on.** 0131 defines `land.pr_ready`, the project's command that
answers `ready`, `pending` or `not-ready` with a reason. This ticket
uses the same command, not a second one, and adds what only Shuyi Crew
knows (the run's worker) and a way to ask without merging: the user
merges here, and `land.merge` is off by default. It doesn't wait for
0131 (a feature, for 0.4.0), and 0131 doesn't wait for it. Whichever lands first adds the field; the second reuses it, and once
both are in, `land`'s merge step merges only on this verdict's `ready`.
0132 has this repository's `pr_ready` command in its Scope too, and the
same rule holds. 0122 (landed) bounds what reaches the conductor, and
0134's watcher hears merges, not a check or a review changing on an
open pull request.

**0134's listener can feed this too.** Its `land.pr_wait` runs
`gh event listen` on each open pull request, and its exit only says
"look now". The same command can listen for more (its help, gh 2.108.0,
read 2026-12-21): merged, closed, draft or ready
(`pull_request.state.changed`), a push (`head.changed`), a conflict
(`merge_conflict`), a finished check suite
(`check_suite.status.changed`), a review (`review.submitted`) and a
comment (`comment.created`). It has no event for a commit status, which
is how CodeRabbit reports, for a check that starts, or for a review
thread being resolved. So the listener makes a change heard sooner, and
the timed read stays for the rest. 0134 is no blocker: without it the
timed read alone does the job, and whichever lands second joins the two.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/prose.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/watch.rs`, `xtask/src/tickets.rs`, `xtask/src/tickets/ready.rs`, `xtask/src/tickets/wait.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`, `docs/land.md`, `studio/skills/conduct/SKILL.md`, `xtask/tests/skills.rs`

**In:**
- **`land.pr_ready`** (0131's field, `{branch}`): one word on the first
  line, `ready`, `pending` or `not-ready`, then a reason. Shuyi Crew
  calls no host itself (`AGENTS.md` rule 4).
- **`shuyi-crew pr <item>`** prints one line, at most 300 bytes: the
  item, the pull request and `ready`, `waiting: <on what>` (`pending`)
  or `needs a fix: <what>` (`not-ready`). It reads the host afresh at
  each call. A run whose worker is still active, or has not handed
  back (the journal), is `waiting: its worker`, whatever the command
  says. No command named, a failed or timed-out command, or an answer
  it can't read is never `ready`: `waiting`, saying why.
- **This repository's command** (`cargo xtask tickets`, over `gh`).
  `ready` only when all of these hold: the pull request is open, not a
  draft and has no conflict; every check run and every **commit
  status** (CodeRabbit reports as one) has succeeded or was skipped,
  and at least one has reported; every `@coderabbitai review` asked for
  has its review delivered (the request counts before any status
  shows); and no review thread is unresolved. A failed check or
  status, a conflict or an unresolved thread is `not-ready`; a pending
  one, a draft or an undelivered review is `pending`.
- **The change is heard.** `watch --until-event` reads the verdict of
  each course item's open pull request every `--every` seconds, holding
  no store lock while the command runs. When it goes from ready to not
  ready, or back, it prints that one line and wakes the conductor. A
  change that stays on the not-ready side wakes nobody.
- **Sooner, with 0134's listener.** Where the project names
  `land.pr_wait`, each of its exits also makes the watcher read the
  verdict at once, by the one listener 0134 runs per pull request, never
  a second one (GitHub limits an account's subscriptions). This
  repository's command then listens for the six event types above. The
  timed read goes on beside it, and is all there is without
  `land.pr_wait` or when the listener fails. If this ticket lands before
  0134, 0134's session adds this.
- **The conduct skill:** the conductor tells the user a pull request is
  ready only on `shuyi-crew pr <item>` saying `ready`, run in the same
  turn right before the message, never from checks, comments or reviews
  it read itself, or from an earlier answer. When the verdict turns
  back, it withdraws the ask in one line.

**Out (do not do):**
- Merging: 0131, 0132.
- The review level that decides which green pull requests need the
  user: 0054.
- The listener itself, and what a merge or a close does: 0134.
- Requesting, retrying or answering a review.

## Implementation steps

1. `config.rs` and `ready.rs`: the field, the verdict, `pr`.
2. This repository's command and profile.
3. The watcher's read and its line on a change; the read on the
   listener's exit, if 0134 is in.
4. The skill and docs.

## Acceptance criteria

- [ ] `shuyi-crew pr` never says `ready` with any of these open, each
      saying what: a failed check run, a failed commit status, a
      pending check run, a pending commit status, a review asked for
      and not delivered, an unresolved review thread, a draft, a
      conflict, no check reported yet, a worker still active, a worker
      that has not handed back, a command that failed (a test each).
- [ ] With all of them closed it says `ready`.
- [ ] The 2026-12-21 case as one test: green and handed back says
      `ready`; a review is then asked for, with no status showing yet,
      and the next call says `waiting`, as does the call with the
      status pending; the watcher prints one line for the change.
- [ ] The line is at most 300 bytes; the watcher adds one line per
      change between ready and not ready and none otherwise.
- [ ] With 0134 in: an exit of a fake `land.pr_wait` makes the watcher
      read the verdict before the next `--every`, with one listener per
      pull request; a change the listener never reports (a commit
      status) is still heard at the next timed read (a test each). If
      0134 isn't in, this line moves to it.
- [ ] The conduct skill says the rule above; `xtask/tests/skills.rs`
      pins it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/ready.rs`: the worker cases and the word
  mapping, with a stand-in command.
- `xtask`: this repository's command with a fake `gh`, one case each.
- `crates/shuyi-crew/tests/watch.rs`: ready to not ready and back, and
  the incident.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, a `Follow-ups:`
line and a `Guard:` line.)*
