---
id: "0006"
title: "Shuyi Crew pins the Shuyi Engine revision it is tested against, a watcher reports what each engine merge changes in the commands it reads, and a ledger records each pin move"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0006 — Shuyi Crew pins the engine

## Context

Nick, 2026-12-12: before Shuyi Crew's first real release (0005), it pins
Shuyi Engine the way the game does. The game's procedure (Visions of
Shuyi's `docs/engine/pins.md`, its ADR-0096):

- **a pin file**, `shuyi-engine.rev`, the engine commit the game builds
  and tests against;
- **a watcher**, `.github/workflows/engine-watch.yml`, scheduled every
  hour, that reads the engine's `main`, and files one `engine-pin` issue
  listing the engine PRs past the pin that a game must look at;
- **a ledger**, `docs/engine/pins.md`, one section per pin move with a
  decision for each such PR, checked in CI (`cargo xtask engine-pin
  --check`).

Shuyi Crew reads the engine only through the commands its profile in
`docs/shuyi-crew-ron.md` names (`AGENTS.md`, rule 4), never as a Cargo
dependency, so its pin is the engine commit those commands are run at.
Today 0002's nightly job runs them at the engine's `main`, unpinned: an
engine change to a command's output turns Shuyi Crew red with nothing to
say what changed.

Two parts of the game's procedure stay out, by engine ADR-0210 §2 (the
engine never waits on Shuyi Crew, and `cargo xtask check-siblings`
fails an engine workflow that names it):

- the engine's `notify-dependents.yml` starts the game's watcher on each
  engine push, with a token of the engine's. Shuyi Crew's watcher runs on
  its own schedule instead, and the engine is public, so it needs no
  token but this repository's own `GITHUB_TOKEN`;
- the game's CI sets a green status on the engine commit it pins, and
  the engine's release waits for it (`engine#3551`). Shuyi Crew's state
  stays here: red in its own CI only.

**Either order with `engine#3770`:** if `engine#3770` is done, the
watcher reads each merged engine PR's `Ticket commands:` lines (the
breaks of the commands' versioned JSON, its `docs/ticket-commands.md`),
and a command's answer is checked against the schema version the pin's
`tools/ticket-commands/` holds; if not, the watcher lists every merged
engine PR that changed `crates/xtask/src/tickets/` or
`crates/xtask/src/ids*` as one that may change a command, and the
nightly run at the pin is the check.

## Nick input

None.

## Scope

**In:**
- **`shuyi-engine.rev`** at the root: one full engine commit hash and a
  newline. 0002's `engine-profile.yml` checks the engine out at it (the
  pinned run, which CI requires), and runs the same commands at the
  engine's `main` too, as a second job that never fails the workflow:
  it prints its result as a notice, the early warning of the next pin
  move.
- **The watcher**, `.github/workflows/engine-watch.yml`: hourly, off
  the hour, and by hand. With `permissions: issues: write` and
  `contents: read` only, and `GITHUB_TOKEN` alone, it reads the engine's
  `main` and the pin (`gh api repos/ibasho-corp/shuyi-engine/compare/<pin>...main`),
  lists the merged engine PRs between them, and keeps one open issue
  labelled `engine-pin` (made if none, edited in place if one is open):
  - the engine PRs past the pin with a `Ticket commands:` line (or,
    before `engine#3770`, that changed the paths above), each with its
    line;
  - the result of the second job at `main`;
  - the rest as a count: "nothing for Shuyi Crew: N PRs".
  It never moves the pin itself, and closes its issue when the pin
  reaches `main`.
- **The ledger**, `docs/engine-pins.md`: one section per pin move,
  newest last, headed `## YYYY-MM-DD: <from 8 hex> → <to 8 hex> (N
  engine PRs), #<this repository's PR>`, with a row per listed engine PR
  and its decision (`fixed: <what Shuyi Crew changed>`, or `nothing to
  change: <why>`), and a line counting the rest. The first section is a
  baseline at the commit the pin starts on.
- **The check**, a test of `crates/shuyi-crew` (no engine crate, no
  parse of the engine's files, rule 4: it reads only this repository's
  pin file and ledger): the last section's `to` is the pin's first 8
  hex, and every row has a decision. CI runs it with the other tests.
- **The procedure** in the `work-ticket` skill and `docs/engine-pins.md`'s
  head: moving the pin is a PR of its own, `Engine pin: <from> →
  <to>`, which writes the section, makes each change its rows name, and
  passes with the pinned run at the new commit.

**Out (do not do):**
- Anything in the engine: no workflow, token, status or gate there
  waits on or names Shuyi Crew (engine ADR-0210). What the engine owes
  is `engine#3770`, which serves any tool.
- Moving the pin automatically: a session moves it, by the procedure.
- A token of any kind: the engine is public, and the watcher acts only
  here.
- The release itself: 0005.

**Estimated size:** about 600 lines (code 150, tests 150, workflows
150, docs 150).

## Implementation steps

1. `shuyi-engine.rev` at today's engine `main`, and the ledger's
   baseline section.
2. `engine-profile.yml` (0002's, or the workflow 0002 writes if it isn't
   done yet: then this ticket writes the checkout and 0002 the commands)
   at the pin, and its second job at `main`.
3. `engine-watch.yml`, with its actions pinned by hash as the rest of
   CI's.
4. The ledger's test.
5. The procedure in the `work-ticket` skill and the ledger's head; one
   manual run of the watcher, its issue linked in the completion notes.

## Acceptance criteria

- [ ] `shuyi-engine.rev` holds a full engine commit, and the pinned
      engine run checks the engine out at it (its log shows the hash).
- [ ] The run at `main` can fail without failing the workflow, and says
      so in a notice.
- [ ] A manual run of `engine-watch.yml` opens or updates exactly one
      `engine-pin` issue listing the engine PRs past the pin; a second
      run edits it, and doesn't open another.
- [ ] The watcher's workflow has only `issues: write` and
      `contents: read`, and no secret but `GITHUB_TOKEN`.
- [ ] The ledger's test fails when the last section's `to` isn't the
      pin, and when a row has no decision.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the ledger's reader (a good ledger, a stale `to`, a row with no
  decision, no section).
- The watcher: one manual run, by hand, in the completion notes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
