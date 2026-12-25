---
id: "0223"
title: "Studio's one press updates Shuyi Crew on Windows while other chats use it, never leaves the computer without a working shuyi-crew, and every press answers at once while its work goes on"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0223 — Studio updates Shuyi Crew while other chats use it

## Context

**It holds 0.4.0, so it says `change: feature`** (`tickets/README.md`,
*Releases*: what a minor can't ship without is part of its feature).
0.4.0's Studio offers the update to 0.4.0's Shuyi Crew by this button, so
it can't ship one that breaks that update on Windows.

Two faults of one press, seen on Nick's computer on 2026-12-24, updating
0.3.0 to 0.3.1. Both are in `installCrew` (`studio/hooks/register.tsx`),
so they are one ticket.

**1. The update failed.** The band said "Shuyi Crew didn't install: Access
is denied. (os error 5)". Afterwards `~/.cargo/.crates.toml` listed 0.3.1
with no programs and 0.3.0 still owning `shuyi-crew.exe`, and the
installed file was still 0.3.0. Some minutes later no process held it.

The likely cause, inferred and not observed: `cargo install` replaces
`shuyi-crew.exe` while one runs, which Windows refuses. Studio itself
starts it all the time, in every open chat: the refresh every 5 s, the
hooks at each edit and commit, a conductor's watcher that runs for hours.
`installCrew` runs one `cargo install` (`installArgv`, `model.ts`), which
builds for minutes and replaces the file at the end, with nothing done
about a running one. So "Try again" builds it all again and can fail the
same way, and with a watcher running it always would.

It is 0209's class: Windows refuses to replace a running program's file.
0209 mended it for a landing's checks; this is the installed program,
which it left alone. Windows does let a running program's file be renamed
within its folder. The way used by hand: build fully first, in a target
folder of its own; rename the old program aside; run the install, which
then takes seconds; put the old one back if it fails.

**2. The press was reported as failed while it worked.** Claude Code
logged `shuyi-studio: ui.press hook skipped: threw ui.press: shuyi-studio
did not answer within 10000ms`. The button's `onPress` returns
`installCrew`'s promise, which ends only when the install does (cargo
alone may take `INSTALL_MS`, 10 minutes). The install went on and
reported by itself. `lookNow` ("Look again") has it too: it waits for a
look under way and then its own, each up to `LOOK_MS`, 5 s, so together
they can reach the limit.

0103 fixed this for presses that submit words, and its Scope named only
those. Its fix held; its guard covers only the level's stops. So the guard
here covers every press.

Builds on 0115 (the press), 0191 (the look before it), 0103 and 0209.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `studio/tests/map.test.ts`, `studio/README.md`, `docs/studio-plugins.md`, `changelog/0223.md`

**In:**
- **An update on Windows succeeds while `shuyi-crew.exe` runs**, in this
  chat, another chat or a watcher. The long build is finished before the
  installed program is touched.
- **The computer is never left without a working `shuyi-crew`.** The time
  with none in place is as short as the way chosen allows, never the
  build. A step that fails, the old program set aside, puts it back. An
  app closed or a session ended in between is mended by the next start or
  look, also where the look finds no `shuyi-crew`. A failed update leaves
  the old version running and the next press working.
- **Cargo's record agrees with the program**: after an update,
  `cargo install --list` names the new version as the owner of
  `shuyi-crew`. It also works from the state the failure above left.
- **The file set aside is cleaned up** once nothing runs from it: at a
  later start or look, skipping one Windows still refuses. Only names
  Studio makes are matched.
- **Two chats that press at once** don't break each other's update: one
  works, the other waits or says so.
- **The program changed is the one cargo owns**, in cargo's own bin
  folder (`CARGO_INSTALL_ROOT`, `CARGO_HOME`, else the default). If
  `shuyi-crew` on `PATH` is another file, it isn't touched.
- **Every press answers at once.** `installCrew` and `lookNow` start their
  work and return; the band and the toast say how it goes, as now, and an
  error in that work is said there, never lost. Every other `onPress` in
  Studio is checked for a wait with no bound of its own.
- macOS and Linux, where a running program's file can be replaced, keep
  the plain install.

**Out (do not do):**
- Stopping a running `shuyi-crew`, or asking the user to close chats.
- A prebuilt program to download instead of cargo's build.
- Making the update start by itself.
- 0209's link for a landing.

## Implementation steps

A suggested plan; say where order matters and why.

1. The two guards first, failing as the reports did.
2. Show the cause: on Windows, with a scratch `--root`, install over a
   program that is running, and note cargo's words and its record after.
   If it isn't the cause, say so here and mend what is.
3. The update in steps: build with `cargo install --target-dir <own
   folder>` and a scratch `--root`, so the installed program isn't
   touched; rename the old one aside; run the real install with the same
   target folder; on a failure, rename back. The rename comes after the
   build, or the computer is without `shuyi-crew` for minutes. Each
   command has `$.process.run`'s 10 minutes at most.
4. Studio must do the rename itself: the `shuyi-crew` installed is the
   old one, so a new command in it can't be relied on.
5. The press: start the work, keep `isPressed` until it ends, return.

## Acceptance criteria

- [x] On Windows, with a `shuyi-crew.exe` running from the installed file
      the whole time, one press updates it; `shuyi-crew --version` and
      `cargo install --list` name the new version (run for real in a
      scratch cargo root, never the installed one, and noted below).
- [x] The build failing, the rename refused, and the install failing after
      the rename each leave the old program in place under its own name,
      and the band says why with the press offered again.
- [x] A start that finds a program set aside and none in place puts it
      back; one that finds both removes the one set aside, and goes on
      where that is refused.
- [x] A press on the install, update, "Try again" and "Look again" buttons
      answers while cargo, or the look, is held for good.
- [x] A test presses every button Studio draws, with every call that can
      be slow held open, and fails when one doesn't answer; a button added
      later and not covered fails it too.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/pane.test.tsx`: the presses, with 0103's `TURN` plugin,
  which reports a press's handler answering, and the machine's `building`
  and `held`; the update's steps in order, each failing in turn; the
  cleanup. These are the `Guard:`.
- On Windows, a real replacement of a running program by the same
  commands: by CI's `windows-latest` job if it can be had without a full
  build of `shuyi-crew`, else by hand, with what was run noted.

**Estimated size:** about 350 lines, most of them tests.

## Completion notes

The cause was as inferred, and shown on Windows 11 in a scratch cargo
root on 2026-12-24 (cargo from the pinned toolchain): with 0.3.0's
`shuyi-crew.exe` running, `cargo install shuyi-crew --version 0.3.1`
ends in `failed to move ... Access is denied. (os error 5)` and leaves the
record of the report, 0.3.1 with no program and 0.3.0 its owner. It is
refused only where the file has one name, as a person's has: over a file
that still had its build's hard link, cargo replaced it while it ran.

The mod's own `installCrew` was then run by Claude Code 2.1.353, from a
scratch copy of the plugin whose `/studio` could start it (a press can't
be made headless), on a scratch root in that failed state, 0.3.0 running
the whole time and another chat's lock two minutes old on the way: the
press answered in 1 ms, the band said it waited, then built, and after 92
s in all `shuyi-crew --version` and `cargo install --list` named 0.3.1.
`shuyi-crew.exe` was missing for about 0.3 s. The next start removed the
program set aside once nothing ran it. Not run for real: the button
itself in the desktop app.

Choices a reader wouldn't expect:

- The second install runs `--offline`, so nothing but the disk can hold
  it while no program is in place.
- One chat at a time is a file, `shuyi-studio.lock` in cargo's root,
  written every 20 s and taken over after two minutes; the start's and
  the looks' mending takes it too, so none undoes another chat's update.
- A failed build is kept (`shuyi-studio` in cargo's root), so "Try
  again" goes on from it; a finished update removes it.
- A program cargo's record doesn't name as `shuyi-crew`'s gets the plain
  install, and cargo's own refusal. Where `PATH` starts another
  `shuyi-crew` after the install, the band says so; before, it said the
  update was in.
- The presses other than the crew row's go through one function
  (`answer`), which answers within two seconds; opening a worker, the
  auto-update answer and the "needs you" press had a wait with no bound.

Guard: `studio/tests/pane.test.tsx`, the tests named (0223): the update's
steps on a machine that refuses as Windows does, each failing in turn;
the mending; two chats; and a press on every Button `register.tsx` draws
with every slow call held, its list compared with the source's Buttons.
21 of them fail on the code before this ticket.

Coordinated: told 0097, 0151, 0167 and 0220 before the first edit
Coordinated: 3752 (its start in the journal has no session handle) unreachable
Coordinated: 0097 (changes five of the same files, no shared piece and no landing order)

Follow-ups: none
