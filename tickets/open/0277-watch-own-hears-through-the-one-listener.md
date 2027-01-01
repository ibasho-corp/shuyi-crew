---
id: "0277"
title: "A session that waits for its own merge uses the listener the clone already has: `watch-own` waits as `shuyi-crew pr --wait` does, and both listen for the watcher's event types"
type: infra
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0258", "0276"]
nick_input: none
completed:
---

# 0277 — `watch-own` hears through the one listener

## Context

The second half of Nick's "figure out how to handle this better"
(2026-12-30; 0276 has the whole story). GitHub allows an account 100 live
subscriptions, one per pull request **and set of event types**. 0276 removes
those of ended pull requests. This keeps an open one from having several.

`cargo xtask tickets watch-own` (0113) starts its own `gh event listen` for
`state.changed` alone. So a pull request the course's watcher hears has two
subscriptions and two `gh` processes of 60 to 70 MB each (0255). 0258 has
`pr <item> --wait` wait on the journal while a live watcher hears the pull
request, and listen itself only when none does. One way to wait is enough.

**Apart from 0276** because 0.4.0 ships without it: once the ended ones go,
a second listener per open pull request costs memory and not the limit. It
is polish, so it takes the patch, and it needs 0258's wait.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/listen.rs`, `crates/shuyi-crew/tests/ready.rs`, `xtask/src/main.rs`, `xtask/src/tickets.rs`, `xtask/src/tickets/wait.rs`, `xtask/src/tickets/wait/tests.rs`, `.claude/skills/work-ticket/SKILL.md`, `docs/announce.md`, `docs/live-state.md`, `changelog/0277.md`

**In:**
- `shuyi-crew pr <number> --wait` works for a pull request with no run in
  this clone: `watch-own` is for a session with no conductor, which may have
  none. Today `--wait` refuses it.
- Where `--wait` listens itself, it asks for the same event types in the
  same order as the watcher, so `gh` reuses the subscription there is.
- When its pull request ended, a wait that listened leaves its subscription
  to 0276's rule, and runs that once as it starts: a clone with no watcher
  is cleaned too.
- `watch-own` finds its pull request as today, waits through `shuyi-crew pr
  <number> --wait`, and keeps its answers (`landed <sha>`, `dropped`,
  `unknown: <why>`, exit 3) and its check that the merge finished the
  ticket. Its own `gh event listen` and the poll beside it go.
- `work-ticket` and `docs/announce.md` name the command and no longer
  describe a listener.

**Out (do not do):**
- Closing another's listener of an open pull request.
- `wait-landed`, which polls and makes no subscription; the wording of
  `shuyi-crew announce --step` for other projects, whose sessions may have
  no Shuyi Crew watcher.

## Implementation steps

1. Check on the stand-in, and in `gh`'s help and GitHub's page, whether two
   listeners on one subscription both get each event. If that isn't certain,
   `--wait` also reads the state every 60 s, as it does now, so a missed
   event costs a minute.
2. `--wait` by number, then `watch-own` on it.

## Acceptance criteria

- [ ] While a watcher hears a pull request, `watch-own` for it starts no
      `gh event listen`; the merge ends it (a test).
- [ ] With no watcher, it starts one listener, of the watcher's types, and
      an ended pull request's subscription is gone after the next wait or
      watcher starts (a test).
- [ ] The watcher killed while `watch-own` waits: it still returns (a test).
- [ ] No code in `xtask/src/` runs `gh event listen` (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above, on the stand-ins.

**Estimated size:** small to medium; `wait.rs` gets shorter.

## Completion notes

*(Filled in by the session that completes the ticket.)*
