---
id: "0197"
title: "The studio pane never stays on an old reading unsaid: it recovers by itself, /studio reads again, it says how old its reading is and why, and the band notices a Shuyi Crew that was replaced while the session runs"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0197 — The pane never stays on an old reading unsaid

## Context

Nick, 2026-12-23, on a chat conducting a course on Shuyi Engine:

> why in the engine sub chat, the studio pane is not showing correct
> goal? and why engine sub chat says it's on studio 0.2.0 but crew
> 0.3.0?

The pane kept showing the finished "Crew 0.3.0 course" after the course
"The first release, and a quick sound check" was set, and typing
`/studio` again didn't refresh it.

**Checked:**

- `shuyi-crew status --pane --json` in the engine's checkout takes about
  2 s and gives the new goal, with and without `--whole`, and the
  `parseSnapshot` of Studio 0.2.0 and of 0.3.0 both read that answer. So
  the CLI's answer and the mismatch of versions are not shown to be the
  cause.
- By that chat's own account, its pane last changed between 18:22 and
  about 21:10 on 2026-12-22. The CLI had been replaced at 18:19 with the
  session running all along, and its working folder first moved into the
  worktree `.worktrees/sound-decision` at 20:40, inside that window. That
  worktree is gone now.

**Read in `studio/hooks/register.tsx`** (0.2.0's `refresh` has the same
three faults, so updating the plugin is no sure fix):

- **`refresh` says nothing when it fails.** A nonzero exit returns, an
  answer it can't parse returns, and the `catch` drops every error: "The
  pane keeps what it drew."
- **One call that never settles ends all refreshing.** `isRefreshing` is
  let go only in the `finally`, so an awaited call that neither answers
  nor fails (`$.session.usage()` has no timeout here) makes every later
  tick return at once.
- **The folder is fixed.** `root` is found once, at `session.start`, and
  the timer keeps it for good. If that folder is removed, each read fails.
- **`/studio` only opens the pane.** Its `command.run` reads nothing.

**Not confirmed: which of these the engine chat met.** The removed
worktree fits the times and proves nothing: nobody has seen what `root`
was in that session. A call that never settled fits as well. Nothing was
recorded, which is part of the fault.

**The two versions.** The band has a line for a Studio older than its
Crew ("Shuyi Studio is older than the shuyi-crew it calls"), in 0.2.0
too. It compares with the version read once, at `session.start`. The
engine chat started before its Crew was replaced, so the line likely had
an old version to compare (not confirmed: the band's state in that
session wasn't read).

**Decided:** the band does say when Studio is older than Crew, as it was
meant to, and learns of a Crew replaced during the session.

Beside 0191 (the band's look for Crew at the start): it looks again while
Crew is missing, silent or older, and stops once it runs. This ticket
covers a Crew that runs, and a pane that has drawn once. Neither blocks
the other; both change `register.tsx`, so whoever lands second merges
`main`.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/pane.test.tsx`, `studio/tests/map.test.ts`, `docs/studio-plugins.md`, `docs/studio-hooks.md`, `changelog/0197.md`

**In:**
- **It recovers by itself.** No awaited call can hold the refresh for
  good: past a bound of its own (longer than the calls' timeouts) a
  refresh is given up as failed, and the next tick reads again. An answer
  that comes after its refresh was given up is never drawn over a newer
  one.
- **A folder that is gone is found again.** When `root` no longer exists,
  the mod looks for the project from the session's folder of now, then
  from the clone's main checkout, which it noted at the start. It stays
  in the same clone: it never shows another project's course.
- **`/studio` reads again.** It opens the pane and starts a read at once,
  in place of one that hangs.
- **The pane says when its reading is old, and why.** Once reads have
  failed for about 30 s, one line under the goal gives the age of what is
  drawn and the reason in plain words: "This is from 21:10. Shuyi Crew
  didn't answer in time." The reasons are told apart: the folder is gone,
  Crew couldn't be started, it didn't answer in time, it answered with an
  error, its answer couldn't be read. An answer of "unchanged" is a good
  read. The line goes with the next good read. A pane that never had a
  reading says the reason in place of "Reading the studio…".
- **The reason is kept:** the last failure's time, its kind and the
  system's own words, readable from the session afterwards, in the way
  0191 keeps its look's (whichever lands first makes it). It is never
  sent anywhere.
- **Crew's version is read again** about every 10 minutes and on
  `/studio`, so the band's two lines on an older Crew and an older Studio
  hold for a Crew replaced during the session.
- The docs' lines on the refresh, and a changelog line.

**Out (do not do):**
- The look for a Crew that is missing at the start, and the install
  press: 0191.
- Updating the plugin itself: the marketplace's auto-update (0115).
- What `status --pane` answers, or how fast.
- The band's row of dots (0179) and the map (0173).

## Implementation steps

1. The tests that fail today first: a call that never settles, a folder
   that is gone, a nonzero exit.
2. Try the removed worktree in a real session, to confirm or drop that
   candidate, and write what was seen in the completion notes. The fix
   covers all of them either way.
3. The bounded refresh and its outcome as data; then the line, `/studio`,
   the folder and the version.

## Acceptance criteria

- [x] With each awaited call of `refresh` in turn never settling, a later
      tick reads and draws a new course's goal (a test each).
- [x] A late answer of a refresh that was given up changes nothing (a
      test).
- [x] With `root` removed during the session, the pane shows the clone's
      course again with no press; with no checkout of that clone left, it
      says that the folder is gone and shows no other project's (a test
      each).
- [x] `/studio` starts a read, also while another hangs (a test).
- [x] Each of the five reasons gives its own line with the reading's age;
      one failed read alone gives none; "unchanged" answers never do; the
      line goes with the next good read (a test each).
- [x] No line shows a path, an id or a branch.
- [x] Crew replaced by a newer version during the session: the band says
      that Studio is older, and no longer once they match (a test).
- [x] In a repository without a `shuyi-crew.ron` nothing runs
      (`AGENTS.md` rule 6).
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/pane.test.tsx`, with a clock the test can tick and calls
  it can leave open: the cases above. They are the guard (`AGENTS.md`
  rule 14).
- `studio/tests/map.test.ts`: the reasons' words, and the age.

## Completion notes

Done as scoped. The bounds are counted in the timer's ticks, so no awaited
call can hold them: a refresh is given up after 25 s, and the line comes
after 30 s without a good read.

Choices a reader wouldn't expect:

- A folder counts as gone when it holds neither `shuyi-crew.ron` nor
  `.git`, so an emptied folder that a removed worktree left behind is gone
  too. The same clone is told by git's common folder, noted at the start.
- A usage window whose hand-off hangs is waited for by one refresh only;
  the later ones read without it, so the pane goes on.
- On another day than today the line gives the day too: "Dec 22, 21:10".
  After a reload of the plugin the time isn't known, and it says "earlier".
- The last failure is shown by `/studio crew`, beside 0191's looks.
- `docs/studio-hooks.md` needed no change.
- The tests' 5 s timer now waits for the test; it rang without end before.

The removed worktree, tried in a real Claude Code 2.1.353 session with a
small probe plugin: once the worktree is removed, every run started in it
is rejected with `ENOENT: ... uv_spawn '...shuyi-crew.exe'`. So the old
refresh, which kept its folder, would have failed at each tick, silently.
That fits the engine chat, but what its folder was is still not known. The
pane itself was tested with the plugin test kit, not watched in the app.

The checks run here: the Studio tests, fmt and the ticket lint; the full
Rust suite, with clippy and cargo-deny, runs in the pull request's CI, as
no Rust changed.

Guard: 23 tests of `studio/tests/pane.test.tsx` marked (0197), each failing
on the `register.tsx` before this change: every awaited call of a refresh
left open in turn, the late answer, the folder gone, the five reasons and
the replaced Crew.

Follow-ups: none
