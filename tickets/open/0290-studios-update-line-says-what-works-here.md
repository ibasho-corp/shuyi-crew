---
id: "0290"
title: "Studio's line on its own update says only what works in the person's setup, with one press that does it where one can, and is absent where there is nothing to do"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0290 — Studio's update line says what works here

## Context

Nick, 2026-12-31, with a screenshot of the band: "Shuyi Studio is older than
the shuyi-crew it calls: it updates itself once auto-update is on (/plugin,
Marketplaces, shuyi-crew, Enable auto-update)". In his setup that can't be
done.

**Why**, read at 264f5a41: `staleRow` in `studio/hooks/register.tsx` compares
two versions and asks nothing about how this Studio was installed. The advice
is wrong in two setups:

- **The marketplace is a folder on this machine.** Claude Code's
  `known_marketplaces.json` then has `shuyi-crew` with `"source":
  "directory"`. It has no auto-update to enable, and the app's Update button
  stays grey. What worked for him: bring the folder up to date, run `claude
  plugin update shuyi-studio@shuyi-crew`, and restart.
- **The chat runs a copy of its own**, under `~/.claude/dev-mods/<session>/`.
  No plugin update reaches it. 0283 brings that copy to what landed, so there
  is nothing for the person to do.

`askRow` ("Keep Shuyi Studio up to date by itself") gives the same advice and
is wrong for the folder marketplace too. It already stays away from a chat's
own copy: `asksAutoUpdate` wants a folder under `plugins/cache`.

**Studio can tell.** Its own folder (`$.plugin.root`) says whether it is a
chat's copy (`previewFolder` in `model.ts`) or an installed plugin. For an
installed one, `plugins/known_marketplaces.json`, beside the `cache` folder
the plugin is in, names the marketplace's `source.source` and its folder.
The mod reads files already (`$.fs.read`); that it may read this one is to be
tried first. The file is Claude Code's own and may change, so one that can't
be read or understood counts as "not known".

0115 made both lines, and 0197 when the first is looked at again.

## Nick input

**Sign-off:** the line in the band for a Studio that is behind, in each setup
of the table below: its words and its button, and that the chat with a copy
of its own shows none.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `docs/studio-plugins.md`, `studio/README.md`, `changelog/0290.md`

**In:**
- One pure function of `model.ts` says the setup, and both lines go by it:

| Setup | Studio is behind | "Keep up to date by itself" |
|---|---|---|
| a chat's own copy (`dev-mods`) | no line | no line |
| marketplace on GitHub or another git address | one press updates it; where auto-update is off, the ask says how to turn it on | as today |
| marketplace is a folder whose `marketplace.json` names a newer Studio | one press updates it | no line |
| marketplace is a folder that is itself behind | "Update the folder <path>, then press", with the press | no line |
| not known, or loaded some other way | no line | no line |

- **The press** runs `claude plugin marketplace update shuyi-crew`, then
  `claude plugin update shuyi-studio@shuyi-crew`, as the band's install of
  Shuyi Crew runs (`startPress`): it says that it works, then "Restart to use
  it", or why it failed in a few words. Where the app finds no `claude`
  program, or one too old for these commands, the line gives the command to
  run instead of the button.
- The words are short and plain, and reuse those of the crew row ("Shuyi Crew
  ... is older than Shuyi Studio", "Update ... to ...").
- `docs/studio-plugins.md` and `studio/README.md` say it.

**Out (do not do):**
- Pulling the person's folder: it may hold their work.
- Bringing a chat's own copy up to date: 0283.
- Writing Claude Code's settings or its `known_marketplaces.json`.
- Restarting the app.

## Implementation steps

A suggested plan.

1. In a real app, see that the mod can read `known_marketplaces.json` and run
   `claude plugin update`, and what each prints. If it can't run it, the
   button becomes the command to copy.
2. The function and its table of tests, then the two rows.

## Acceptance criteria

- [ ] Each row of the table is a test: what the band shows, and that no line
      names auto-update where the marketplace is a folder.
- [ ] The press runs those two commands, only on a press, and the band says
      how it ended; a failure and a missing `claude` are tests too.
- [ ] A `known_marketplaces.json` that is missing, isn't JSON or has another
      shape shows no line and breaks nothing.
- [ ] Seen once in the real app with a folder marketplace: the press, a
      restart, and the line is gone (in the completion notes).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/pane.test.tsx`: the table, the press and its failures.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
