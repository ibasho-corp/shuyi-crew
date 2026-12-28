---
id: "0166"
title: "When a sign-off item is green (any one, for a project with land.host_checks, else the one holding the land lock), the user is shown the change itself and not a list to check: a pane change is loaded into the session's live mod, merged with main, and restored after, any other visible change gets a one-click private preview, the pane draws it as needs-you with that one action, and the user's yes in the main chat is the sign-off after which it lands"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0097"]
nick_input: sign-off
completed: 2026-12-27
---

# 0166 — A sign-off item is shown live, not listed

## Context

Nick, 2026-12-20, about a `nick_input: sign-off` item (a UI or UX change
he must look at before it lands). The conductor sent him the pull
request link and a written list of what to check. His words:

> yea a list of what to check ain't it, usually I would get the pane
> reloaded w the changes OR an artifact / localhost showing me what
> needs me

He also agreed that waiting on a merge is "bookkeeping secretarial
stuff" he should not be in. That is 0131 and 0132's (the agent merges);
this ticket is the other half: the look.

Today a sign-off item reaches him as chat text (a link and a checklist),
the studio pane does not show it, and seeing a pane change means copying
the branch's `studio/` into the dev-mods folder by hand (the folder the
desktop app loads the session's live mod from) and putting main's back.

And on the order, asked of the conductor the same day: "when it's the
landing turn, I hope, so they aren't overriding themselves over and
over again". Only the sign-off item that holds the land lock (the head
of the landing queue) is ever loaded into the live pane; the next one
waits until that one merges or is declined, and each preview is the
branch with main merged in, so it already shows what landed before it.

Builds on 0089 (the sign-off item and `shuyi-crew sign-off`), 0097 (the
pane answers a needs-you worker, and workers are sub-sessions), 0131 and
0132 (an approved item lands without asking him to merge).

## Nick input

**Sign-off:** run a course with one sign-off pane item. When its pull
request is green, the pane should redraw with that branch's change and
show one line, "Needs you: <its title>". Say yes in the
main chat; the item should land and the pane should return to main's.
Say no on a second item; the pane should return to main's too.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/preview.rs`, `crates/shuyi-crew/src/main.rs`, `docs/land.md`, `docs/studio-plugins.md`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/`, `studio/skills/conduct/`, `studio/types/index.d.ts`, `crates/shuyi-crew/src/{conduct,config,context,course,deadline,detach,live,mcp,plan,ready,status,store,watch}.rs`, `crates/shuyi-crew/schemas/`, `crates/shuyi-crew-plan/src/`, `crates/shuyi-crew/tests/land.rs`, `docs/{course,live-state,shuyi-crew-ron,status}.md`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- **One command, `shuyi-crew preview <item>`** (and `preview --restore`),
  run by `land` itself when the item has a sign-off, its pull request is
  green and it holds the land lock (for a project with
  `land.host_checks`, where nobody holds it: any green sign-off item,
  ticket 0212), never by an agent's own copy. It:
  1. makes the preview branch's tree: the item's branch with `origin/main`
     merged in (in a scratch worktree under the git common dir's
     `shuyi-crew/`; a conflict makes the item `snag`, not a preview);
  2. for a change under `studio/`: copies that tree's `studio/` into the
     session's live mod folder (the folder the Studio mod is loaded
     from; its path is read from the mod's own install record, never
     guessed) after saving main's copy beside it, so the pane redraws
     with it, and records `preview: loaded` for the item in the
     journal;
  3. for another visible change (a page, a UI of the user's project):
     the project's `shuyi-crew.ron` names the command that starts a
     local preview (`land.preview`, optional); it runs on the preview
     tree, and the answer holds its `http://localhost:` address, or,
     where the project names an artifact builder instead, a private
     artifact. Publishing an artifact stays private to the user: never
     shared, never public;
  4. `preview --restore`, run by `land` after the yes (before it lands)
     or the decline, puts main's `studio/` back, stops what it
     started, and records `preview: restored`. A crash is covered: the
     next `plan`, `watch` or session start restores a preview whose
     item no longer holds the lock.
- **One preview at a time, the lock holder's.** `preview` refuses an
  item that doesn't hold the land lock (the head of the landing
  queue); with `land.host_checks`, one while another's is loaded. The second green sign-off item is not loaded until the first
  merges or is declined; the pane shows it as waiting, not as a second
  preview. Each preview is the branch merged with main, so it shows
  what landed before it.
- **The pane**: the item shows as one line, "Needs you: <its title>",
  in the band and at the top of the pane (Nick, 2026-12-27). For a pane
  change, a press on the band's line opens the pane; a localhost or
  artifact preview has its link, "Open it". The "needs you" count leaves
  the item out. No checklist is the prompt.
- **The yes is the sign-off.** The user's yes in the main chat reaches
  `shuyi-crew sign-off <item>` (0089, 0158) and `land` then lands the
  item; with 0131's opt-in `land` merges, and he is never asked to merge
  it. A no restores main's pane and holds the item with its reason.
- The `conduct` skill and the worker brief name this as the way a
  sign-off is asked: the conductor says one line ("Needs you: <its
  title>") and
  does not paste a checklist.

**Out (do not do):**
- Loading any item that does not hold the land lock into the live pane,
  but with `land.host_checks` any green sign-off item, one at a time.
- Publishing or sharing an artifact beyond the user; opening a port
  beyond localhost.
- Merging (0131/0132).
- Weakening a harness permission or editing the user's settings: the
  mod folder is written by the command through the path the mod itself
  records.

## Implementation steps

A suggested plan.

1. The preview tree and the mod-folder swap (`preview.rs`), with main's
   copy saved and restored atomically (write beside, rename).
2. The lock-holder rule, reading the landing queue `land` already keeps.
3. The journal records `preview: loaded` and `preview: restored`, and the
   snapshot carries a `preview` field per item; the pane reads it
   (`model.ts`, `register.tsx`).
4. `land.preview` in `shuyi-crew.ron`'s schema and `docs/shuyi-crew-ron.md`.
5. The skill, the brief and the docs. Order matters only for 1 before 3.

## Acceptance criteria

- [x] A green sign-off item holding the lock is loaded: `preview` puts its
  branch merged with main into the live mod folder, and the pane
  snapshot shows needs-you with the preview action.
- [x] Two green sign-off items: only the lock holder's is loaded; the
  second is waiting until the first merges or is declined, then loaded.
- [x] After the user's yes, or a decline, the live mod is main's again
  and the journal says `preview: restored`; after a crash the next
  `plan` restores it.
- [x] A non-pane visible change gets a localhost address (or a private
  artifact), never a shared one.
- [x] A preview that conflicts with main makes the item `snag`, with no
  mod folder touched.
- [x] After the yes the item lands with no request that he merge.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A fixture: a sign-off item's pull request goes green; the pane
  snapshot shows needs-you with the preview action (`studio/tests/`).
- A fixture with two green sign-off items: the mod folder holds only the
  lock holder's `studio/`; after its merge, the second's.
- The mod folder equals main's after a yes, after a decline, and after
  a simulated crash followed by `plan`.
- `preview` refuses an item not holding the lock; refuses to publish
  anything public.

## Completion notes

**Done.** `land` shows a green sign-off item (`preview.rs`): a change of
Shuyi Studio in the conductor's pane, any other through the project's
`land.preview`. `sign-off` and `preview --decline` take it down, `plan`,
the watcher and the mod's start settle what a crash left. The pane and the
band draw one line, "Needs you: <its title>". The skill, the briefs and the
docs say so.

**The wording is Nick's** (2026-12-27, on a mockup): the first one was "hella
claude-ism", "why not Needs you like our wording elsewhere", and the sentence
that said the change was loaded was "redundant and unnecessary".

**Choices a reader wouldn't expect:**

- **The map's legend keeps the needs-you mark without a number** when the
  item with its own line is the only one, as its desk still shows the mark.
- **`main`'s saved files are in the store, not beside the mod folder**, as
  the Scope says: a second copy under `dev-mods/` loads as a mod of its own.
- **The mod names its folder itself** (`preview --mod`), from the
  conductor's chat alone and only for a copy made for that chat. An
  installed plugin is shared by every chat, so it is never changed, and the
  hold says the change can't be shown.
- **An unsigned item is pushed** where the project names `land.pr_ready`:
  without its checks it could never be green. It was refused before the
  push. A project without `pr_ready`, or on a local main, keeps the old
  hold, and its worker asks.
- **A signed-off item is merged by `land.merge`**, which 0131 left to the
  user: `a_sign_off_item_is_merged_only_once_the_user_signed_it_off` asserts
  both halves.
- **Whether an item is a sign-off one is also asked outside its own
  branch.** `graph` ran in the item's worktree alone, whose branch has
  moved the ticket to `done/` by the time it lands, so in this repository
  no sign-off item was ever held. This item's own landing showed it.
- **A green branch behind `main` is shown at once**, merged with it. Its
  checks run again when it lands.
- **A preview's command runs for three days at most**, and has ten minutes
  to print its address. One that ended is taken down and said, as its link
  is dead.
- **"Private" is the project's word for an artifact** (`private
  https://claude.ai/...`): no address says who can open it. Any other
  address is refused.
**Not verified:** the mod's own call from a real chat's folder, as the test
kit can't set the plugin's root; its gate and the program's side are tested.
The app redrawing the pane from the changed files was not seen either.

**Notes for Nick:** the first sign-off item after this is the real look: the
pane changes by itself and a line says "Needs you: <its title>".

Follow-ups: none
