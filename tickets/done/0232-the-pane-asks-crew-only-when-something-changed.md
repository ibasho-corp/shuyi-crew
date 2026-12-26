---
id: "0232"
title: "Studio's pane starts `shuyi-crew` only when the journal, the plan or the branch changed, and once a minute otherwise, not every 5 seconds in every open chat"
type: feature
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0232 — The pane asks Crew only when something changed

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

In each open chat of a Crew project the mod runs `shuyi-crew status
--pane --json --whole --since <digest>` every 5 s (`EVERY_MS` in
`studio/hooks/register.tsx`), day and night, whether or not a course is
in force. Nearly every answer is `unchanged`.

Measured on 2026-12-24 and 25 on Nick's machine (24 logical processors),
one run each, a command's whole process tree counted by a Windows job
object. Other work kept the machine at 99 to 100% busy all the while, so
CPU seconds are the figure to trust, and wall times are longer than on a
quiet machine.

- One such call took 0.2 to 0.4 s of CPU and 6 to 7 processes. In this
  repository the installed program hands over to the checkout's own
  build, which adds one process.
- That is 150 to 290 s of CPU an hour for each open chat, and about 5,000
  processes (computed). Eight chats left open for ten hours make 3 to 6
  hours of CPU.

The answer hangs on few things: the journal, the last plan
(`pane/plan.json`), the branch checked out (`me`), and the machine for
the cap. The first three are files, and the mod can ask a file's time
with `$.fs.stat`, which starts no process.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`, `docs/studio-plugins.md`, `changelog/0232.md`

**In:**
- **Each tick looks at the files first:** the time and size of the
  store's `journal.jsonl` and `pane/plan.json`, and of the worktree's
  `HEAD`. When none changed since the last good read, no process starts.
- **At least once a minute** it asks anyway, since the cap moves with the
  machine and no file says so.
- **A file that can't be looked at counts as changed**, so the pane is
  never staler than today because of a failed look.
- **What the pane says of an old reading (0197) stays true:** a tick that
  found nothing changed is a good one, and the time the pane gives is
  that tick's.
- `/studio`, a press, and the first read ask at once, as today.
- The common git folder is already asked for at the start
  (`cloneOf`), and is asked for again only when the root changes.

**Out (do not do):**
- A process that stays and pushes changes to the pane.
- `status --pane` itself, or its answer's format.
- Pausing while the pane is hidden: the band and the toasts come from the
  same reading.

## Implementation steps

1. The decision (ask or not) as a pure function in `model.ts`.
2. The looks in `readStudio`, then the tests on a clock of their own.

## Acceptance criteria

- [x] Over ten minutes with nothing changed, a chat starts `shuyi-crew
      status` at most 11 times (120 today).
- [x] A new journal event, a new plan and a branch switch each show
      within two ticks, as today.
- [x] A look that fails is followed by a read in the same tick.
- [x] No "old reading" line appears while nothing changes.
- [x] The checks in `AGENTS.md` rule 9 pass, and the plugin's tests.

## Tests required

- The count over ten minutes, which is the guard.
- Each of the three changes, a failed look, and a minute gone by.

## Completion notes

Each refresh first looks at the time and size of the journal, the last plan
and the checkout's `HEAD` (`lookAtFiles`), and `asksCrew` in `model.ts`
decides. Idle, a chat now starts `status` once a minute, not twelve times.

Choices a reader wouldn't expect:

- A journal or a plan that isn't there yet (`ENOENT`) is an answer, "none",
  not a failed look: else a project nobody has planned in would be asked
  every 5 s for good. Any other error, and a missing `HEAD`, is a failed
  look. The engine's words for a missing file were read in Claude Code
  2.1.353 with a small probe mod.
- After a read that failed, each tick asks until one goes well, though no
  file changed.
- The end of a turn looks first too, as a tick does. The usage window goes
  to the cap with a read, so up to a minute later than today.
- What the board draws from no file of the three waits for that minute as
  well: the cap, and a thread's unread count once a message is only read.
- The start's one git call now also gives the checkout's own git folder,
  where a worktree's `HEAD` is. While a look fails, git is asked anew at
  most once a minute, for a checkout made again elsewhere.

0097 landed first. Its check of a peer's message asked Crew at every one
that came to a chat that isn't waiting for the person; it now looks at the
files first too.

Tested with the plugin test kit, not watched in the app, and the CPU it
saves was not measured again.

Guard: the tests of `studio/tests/pane.test.tsx` marked (0232), first the
count over ten minutes, with the files there and with none written yet.

Follow-ups: none
