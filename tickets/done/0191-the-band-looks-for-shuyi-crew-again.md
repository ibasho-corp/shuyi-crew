---
id: "0191"
title: "The band looks for Shuyi Crew again instead of saying \"isn't installed\" for a whole session, and its press never installs over a Crew that runs"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0191 — The band looks for Shuyi Crew again

## Context

On 2026-12-21, in a desktop session on this repository, Shuyi Studio's
band said "Shuyi Crew isn't installed here, so the studio is empty and
its checks before an edit and a commit are off." with the press "Install
Shuyi Crew 0.2.0". Nick asked:

> "btw should I click this for this session?"

Shuyi Crew was installed: `~/.cargo/bin/shuyi-crew.exe`, built from
`main` at 22:04, on `PATH`, answering `--version` in 0.04 s when checked
just after Nick asked, at 23:02.

**Confirmed by reading `studio/hooks/register.tsx`:**

- **One look per load.** `session.start` calls `crewRuns` once and
  writes the answer to `cli` (`canRun`, `crewVersion`). Nothing looks
  again: `startRefreshing` starts the only timer, and only where
  `canRun` is true. The one other call of `crewRuns` is in
  `installCrew`, after cargo has finished. So one wrong or old answer
  lasts until the mod loads again.
- **Every failure reads as "not installed".** `crewRuns` returns null
  for a program that isn't there, for its 5 s timeout, for any other
  error of `$.process.run` and for a nonzero exit. `crewNeed` turns each
  into `install`.
- **The press doesn't look first.** `installCrew` checks `cargo`, then
  runs `cargo install shuyi-crew --version <the plugin's> --locked`.
  Here that would have put the published 0.2.0 over a newer local build
  that also calls itself 0.2.0 and that other sessions were using.
- **The update message has the same fault.** "Shuyi Crew X is older than
  Shuyi Studio" comes from the same single look, so it stays after Crew
  is updated elsewhere, and its press runs the same install, which could
  replace a newer Crew with an older one.

**Not confirmed: which failure the single look met.** The program was
moved away and reinstalled with `cargo install` between about 22:03 and
22:04, so a load in that gap would find none. A look that timed out on a
busy machine would read the same, as nothing records the reason. The
app's own `PATH` lacking Cargo's folder is possible too, but nothing
points to it. The fix covers the first two; the third is truly "can't
start it", and `installCrew` has words for it after an install.

**It happened again, and that gap doesn't explain it.** On 2026-12-23 at
about 00:38 the conductor's chat showed "Shuyi Crew isn't installed
here" with "Install Shuyi Crew 0.3.0". Crew 0.3.0 had been installed at
22:03 the evening before and answered `--version` in 0.4 s. The dev
mod's files were last copied at 00:01, and the chat had been compacted at
00:33. Which failure the look met is unconfirmed here too, and so is
whether the compaction made the mod load and look again. Two sightings
with no cause found is why the look's reason must be kept (In).

**The band is also wrong about the checks.** `studio/hooks/rail.sh`
looks for `shuyi-crew` at every call, so the checks before an edit and a
commit come back by themselves once Crew is there. What stays off all
session is the mod's part: the pane, the map, the usage reading and the
words on a refused edit.

Not a cause: this repository's hand-off to the checkout's own build
(`shuyi-crew.ron`, `crew`). `--version` is never handed off
(`crates/shuyi-crew/src/handoff.rs`).

Builds on 0115 (the band's press). **Overlaps in files, not in
behaviour:** 0179 changes the band's row of dots and leaves its notes
rows alone, which are what this ticket changes. 0197 is the pane that
stays on an old reading once Crew was found. 0138 and 0190 also touch
`register.tsx`. None is a blocker, and neither order is wrong: whoever
lands second merges `main`.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/pane.test.tsx`, `studio/tests/compact.test.tsx`, `studio/tests/map.test.ts`, `docs/studio-plugins.md`, `docs/studio-hooks.md`, `CHANGELOG.md`

**In:**
- **The look has three answers:** it runs (with its version), it is
  missing (the system found no such program), or it didn't answer (a
  timeout, a nonzero exit, any other error). Only "missing" is called
  not installed.
- **The reason is kept.** Each look that doesn't find Crew running keeps
  the time, which of the two other answers it was, and what the system
  gave: the error's own text, the exit code, or the timeout and how long
  it waited, with the first look's kept beside the last one's. The band's
  message says the reason in plain words, and the whole of it can be read
  afterwards from the session, also once Crew was found. Where it is kept
  is the worker's choice, said in the docs; it is never sent anywhere.
- **It looks again.** While Crew is missing, didn't answer, or is older
  than the plugin, the mod looks again about every 30 s, one look at a
  time, and none while an install runs. Once Crew runs and isn't older,
  the looking stops. Hiding the notice doesn't stop it.
- **The studio turns on by itself.** When a look finds Crew running, the
  mod does what it does after an install: updates `cli`, clears the
  band's message (a failed install's and the no-cargo one included) and
  starts refreshing, once.
- **The press looks first.** Install, Update and Try again each look
  before anything else. Crew runs and isn't older than the plugin: turn
  the studio on, run no cargo, and say that Shuyi Crew is already here.
  Missing, or older: install, as today. Didn't answer: don't install,
  and show the message below.
- **A message for "didn't answer":** the band says Shuyi Crew didn't
  answer, that the studio is empty for now and that it is looking again,
  with a "Look again" press and Hide. It doesn't say Crew isn't
  installed or that the checks are off, and offers no install.
- The docs' lines on the single look at `session.start`
  (`docs/studio-plugins.md`, part 1; `docs/studio-hooks.md`, *The CLI
  isn't installed*), and a changelog line.

**Out (do not do):**
- The band's row of dots and its width (0179), and the map.
- `rail.sh` and the settings hooks: they already look at each call.
- Telling a local build from a published one of the same version. A
  press that never installs over a Crew that runs makes it unneeded
  here.
- Finding Cargo's folder when the app's `PATH` lacks it.
- Watching a Crew that runs and later goes away: `refresh` keeps what it
  drew.

## Implementation steps

1. Make `crewRuns` return the three answers. Check how the real
   `$.process.run` reports a missing program and a timeout; the tests'
   stub throws `failed to start: ENOENT: Command '…' not found`. An
   error it can't place is "didn't answer".
2. Carry the answer in `Cli`, and let `crewNeed` decide from it.
3. Take the "Crew is here" part out of `installCrew` into one function
   that the look, the press and the install all use.
4. Add the slow look on `$.clock`, and the look at the start of the
   press.
5. Add the message, the tests, the docs and the changelog line.

## Acceptance criteria

- [x] A session that starts with no `shuyi-crew` shows the install
      message; once the program is there, the next look turns the studio
      on with no press, no cargo and no restart.
- [x] A press on Install, Update or Try again when Crew by then runs and
      isn't older than the plugin runs no `cargo` command and turns the
      studio on.
- [x] A press when Crew is still missing, or still older, installs as
      before (0115's tests pass, their stubs changed only as needed).
- [x] A look that times out, or exits nonzero, never draws "isn't
      installed" or an install press, and a later look that answers
      turns the studio on.
- [x] "Shuyi Crew X is older than Shuyi Studio" goes away by itself once
      Crew is updated outside the session.
- [x] After a look that found no program, one that timed out and one that
      exited nonzero, the kept reason tells the three apart with the time
      and the system's own words, and is still there once a later look
      found Crew (a test each).
- [x] Looks never overlap, none runs during an install, they stop once
      Crew runs and isn't older, and the refresh timer starts only once.
- [x] In a repository without a `shuyi-crew.ron` nothing looks for Crew
      (`AGENTS.md` rule 6).
- [x] The checks in `AGENTS.md` rule 9 pass, and Studio's own tests.

## Tests required

The guard (`AGENTS.md` rule 14) is these, in `studio/tests/pane.test.tsx`,
with a clock the test can tick:

- Missing at the start, there later: the studio turns on at the next
  look.
- Missing at the start, there before the press: no `cargo` call in
  `m.ran`.
- A timeout and a nonzero exit at the start: the "didn't answer"
  message and no install press; then an answer turns the studio on.
- A press whose look gets no answer: no `cargo` call.
- Older at the start, updated elsewhere: the message goes; and a press
  after that update runs no `cargo`.
- Two ticks during one slow look start one look; a tick during an
  install starts none; ticks after Crew is found start none.

In `studio/tests/map.test.ts`: `crewNeed` for each of the three answers
and for an older version.

## Completion notes

A look for `shuyi-crew` now answers one of three things (runs, missing,
silent), is repeated every 30 s until Crew runs and isn't older than the
plugin, and is what every press on the band's crew row does first.

Choices a reader wouldn't expect:

- **Where the reason is kept:** the mod's session state (`failedLooks`),
  shown by a new `/studio crew`. Its answer is marked for the person
  only, so it goes in no request to the model.
- **What counts as missing.** Run once in the real app (Claude Code
  2.1.353, Windows), `$.process.run` gives `failed to start: ENOENT:
  Command 'x' not found ...` for a missing program, `aborted: still
  running after 1000ms` for a timeout, and an ENOENT of another wording
  for a missing working folder. Only the first, or a bare `spawn
  shuyi-crew`, reads as missing. The wording on macOS and Linux wasn't
  seen: one it doesn't know reads as "didn't answer", which offers no
  install.
- **An older Crew that then stops answering** stays an older Crew, so
  what the studio drew stands; a press then says it didn't answer.
- **The tests' stubs answer `{ deny }`.** One that throws is skipped by
  the test kit, and its words never reach the mod.

What the two sightings' looks met stays unknown; the next one can be read
with `/studio crew`.

Guard: the 0191 tests in `studio/tests/pane.test.tsx` (looks, presses,
kept reasons, no overlap) and `studio/tests/map.test.ts` (`crewNeed`,
`lookFailure`).

Coordinated: told 0135, 0145, 0176 and 0198 before the first edit; 0145,
0176 and 0198 share only `CHANGELOG.md`, a line each, with no order.

Follow-ups: none.
