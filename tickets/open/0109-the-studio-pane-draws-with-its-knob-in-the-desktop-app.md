---
id: "0109"
title: "The studio pane draws in the desktop app with its level knob: the knob's `Client` region no longer blanks the whole pane"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] In the desktop app, `/studio` in a repository with a course in
      force draws the map, up next and the slider with its knob; a drag
      and a drop still put the stop's words in the chat.
- [ ] Where the knob's module can't start, the rest of the pane still
      draws, with the stops' buttons.
- [ ] The completion notes name the cause and a `Guard:` line.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A pane test that fails on the cause found, run in CI's `studio` job.
- A manual check in the desktop app, its screenshot in the PR.

## Completion notes

