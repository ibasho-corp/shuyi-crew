---
id: "0109"
title: "The studio pane draws in the desktop app with its level knob: the knob's `Client` region no longer blanks the whole pane"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0109 — The studio pane draws in the desktop app with its level knob

## Context

On 2026-12-19 Nick loaded `studio/` from `main` (838bbb5) as a mod in a
desktop-app session (Claude Code 2.1.352), its `shuyi-crew` calls
pointed at the worktree's own build. `/studio` opened the pane, and the
app showed only its placeholder: "shuyi-studio has not drawn in this
pane". The band above the prompt drew. Neither the engine (no hook
failure line in the transcript) nor the app's logs said why.

What was ruled out: the data (the plugin test kit draws the whole
desktop tree from the real `status --pane --json`, 11 `Svg`s and the
knob region), the size (about 58 KB, against the fixtures' 50 KB) and
the stale tab (closed and opened again). With one change in the loaded
copy, the knob's region off (`false && Client !== undefined && (…)` in
the `Pane` render) and the stops' buttons drawn on the desktop too, the
whole pane drew at once.

So the slider's knob, the `Client` region over the slider that runs
`hooks/knob.tsx` in the app (0099), blanks the whole pane. 0099's
sign-off drew it in a preview copy built before 0103, 0105 and 0108
changed `register.tsx`: a fix that didn't hold (`AGENTS.md`, rule 14).
The regression is somewhere between that preview and `main`; the
`Client` element's props (`module`, `props`, `width`, `height`), the
region `Box` around it, or how the app resolves `./knob.tsx` from a
mods folder are the first suspects.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/knob.tsx`, `studio/tests/pane.test.tsx`

**In:**
- Find why the desktop app draws nothing for a pane whose tree holds
  the knob's `Client` region, and fix it in the mod, so the desktop pane
  draws the map, up next and the slider with its knob, as 0099 signed
  off.
- Should the knob still fail to start in some app (an older one, a
  refused module), the rest of the pane draws: the map, up next, and the
  stops' buttons in the knob's place.
- A guard that fails when the knob's region would blank the pane again.

**Out (do not do):**
- The pane's counts and which runs it shows (0110).
- A change to the slider's look or behaviour beyond what the fix needs.

## Implementation steps

1. Reproduce: load `studio/` as a mod in a desktop session (the
   `plugin-authoring` skill's mods folder, `shuyi-crew` pointed at the
   worktree's build) and run `/studio`; then bisect the `Client`
   element's props and its region `Box` against the 0099 preview's tree.
2. Fix the cause; keep the knob's props and its `ui.message` as 0099
   and 0103 built them.
3. Add the guard in `studio/tests/pane.test.tsx` for the cause found
   (for example the `Client` element's exact props, or the tree the
   desktop draws when the module can't start).

## Acceptance criteria

- [x] In the desktop app, `/studio` in a repository with a course in
      force draws the map, up next and the slider with its knob; a drag
      and a drop still put the stop's words in the chat.
- [x] Where the knob's module can't start, the rest of the pane still
      draws, with the stops' buttons.
- [x] The completion notes name the cause and a `Guard:` line.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A pane test that fails on the cause found, run in CI's `studio` job.
- A manual check in the desktop app, its screenshot in the PR.

## Completion notes

**The cause was not the knob.** Since 0108 every hook hands its event on
until `session.start` has found `shuyi-crew.ron`, and the Pane hook
tested that on a module variable (`active`) before reading any state.
When the desktop draws the pane before the start has finished (a pane
restored with the window, or open across a reload, which starts the
module's variables over), the hook answers nothing and reads nothing,
and the app keeps that answer: no write it read can draw it again, and
closing and reopening the tab never calls the hook. Whether the pane
drew was a race. A desktop session reproduced it: the only draw after a
reload came 64 ms before the start, and `/studio` after closing the
tab raised no draw at all. Nick's "knob off" edit drew because that
reload won the race. 0099's preview had no such gate; 0108 added it,
after 0099's sign-off.

Bisected first in the desktop app: the knob as `main` draws it, with
and without its `./map` type import, 0099's preview knob, the region
Box, and `main`'s whole desktop tree with and without the knob, the hit
buttons, the legend, up next and the map, all drew and all posted their
drops.

What changed in `studio/hooks/register.tsx`:
- The drawing hooks (Pane, band, tool row) gate on `started($)`, the
  `cli` state `session.start` writes, read through the engine: a site
  drawn before the start is drawn again by that write, and a reload
  draws at once, as `$.state` outlives the module. The other hooks keep
  `active`. In a repository without a `shuyi-crew.ron` `cli` stays null,
  so the mod still does nothing there (0108's test).
- A `ui.fault` hook: a failed knob region (`level-knob`) sets
  `isKnobDown` (a new state key in `types/index.d.ts`), and the pane
  then draws the slider with its knob and the stops' buttons under it,
  as VS Code does; each load starts the knob afresh.

The knob's props, its `ui.message` and `knob.tsx` are as 0099 and 0103
built them. Checked in the desktop app (Claude Code 2.1.352) with this
branch's mod: the pane draws the map, up next and the slider, a drop
puts "Set the level to Designer." in the chat, a reload draws at once,
and a knob made to throw is reported (`ui.fault`, phase `render`) and
the pane draws again with the stops' buttons, a press on one putting
its words in the chat.

Guard: `studio/tests/pane.test.tsx`, "a pane or band the app draws
before the start has found shuyi-crew.ron is drawn again once it has,
the knob with it (0109)" mounts both before the start and fails on the
old gate; "a knob whose region fails on the desktop leaves the rest of
the pane drawn, with the stops' buttons in its place (0109)" fails if
the pane draws the knob after a fault or loses the rest. Both fail on
`main`'s `register.tsx`.

Coordinated: told 0110 (`local_5cfe1997-8133-448f-bdce-2c42fa796b15`)
before the first edit. It answered "me too" on `register.tsx` and
`pane.test.tsx`: 0110 lands first, 0109 second, with no draft, as
neither side has work to do once the other lands beyond the merge.

Follow-ups: none.
