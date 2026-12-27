---
id: "0166"
title: "When a sign-off item is green (any one, for a project with land.host_checks, else the one holding the land lock), the user is shown the change itself and not a list to check: a pane change is loaded into the session's live mod, merged with main, and restored after, any other visible change gets a one-click private preview, the pane draws it as needs-you with that one action, and the user's yes in the main chat is the sign-off after which it lands"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0097"]
nick_input: sign-off
completed:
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
show a needs-you item with one "look at this" action. Say yes in the
main chat; the item should land and the pane should return to main's.
Say no on a second item; the pane should return to main's too.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/preview.rs`, `crates/shuyi-crew/src/main.rs`, `docs/land.md`, `docs/studio-plugins.md`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/`, `studio/skills/conduct/`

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
- **The pane**: the item shows in the needs-you group with the text
  "look at this" and one action (reload for a pane change, which
  is already done, so the action reads "it's loaded, look at the pane";
  open the link for a localhost or artifact preview). No checklist is
  the prompt.
- **The yes is the sign-off.** The user's yes in the main chat reaches
  `shuyi-crew sign-off <item>` (0089, 0158) and `land` then lands the
  item; with 0131's opt-in `land` merges, and he is never asked to merge
  it. A no restores main's pane and holds the item with its reason.
- The `conduct` skill and the worker brief name this as the way a
  sign-off is asked: the conductor says one line ("it's loaded") and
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

- [ ] A green sign-off item holding the lock is loaded: `preview` puts its
  branch merged with main into the live mod folder, and the pane
  snapshot shows needs-you with the preview action.
- [ ] Two green sign-off items: only the lock holder's is loaded; the
  second is waiting until the first merges or is declined, then loaded.
- [ ] After the user's yes, or a decline, the live mod is main's again
  and the journal says `preview: restored`; after a crash the next
  `plan` restores it.
- [ ] A non-pane visible change gets a localhost address (or a private
  artifact), never a shared one.
- [ ] A preview that conflicts with main makes the item `snag`, with no
  mod folder touched.
- [ ] After the yes the item lands with no request that he merge.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A fixture: a sign-off item's pull request goes green; the pane
  snapshot shows needs-you with the preview action (`studio/tests/`).
- A fixture with two green sign-off items: the mod folder holds only the
  lock holder's `studio/`; after its merge, the second's.
- The mod folder equals main's after a yes, after a decline, and after
  a simulated crash followed by `plan`.
- `preview` refuses an item not holding the lock; refuses to publish
  anything public.

## Progress

Checkpoint, 2026-12-26: the Rust side is written and clippy is clean. No
new behaviour has a test yet, and the mod, the docs and the skill are
untouched. The claim isn't pushed (`cargo xtask ticket claim 0166`): the
branch is only local.

**Done**
- `crates/shuyi-crew/src/preview.rs`: `preview <item>`, `--restore`,
  `--decline <item> --why <text>`, `--mod <folder>`. The state is in
  `<store>/preview/`: `state.json`, written before anything outside the
  store changes, `mod.json`, `tree/`, `main/`, `out.log`, `err.log`,
  `server`, `lock`. `settle` takes down what is over or half done, then
  loads the next that waits; `plan` and the watcher's pass call it.
- The `preview` journal event (`loaded`, `waiting`, `conflict`, `none`,
  `restored`, `declined`), its schema, `land.preview` in `config.rs`,
  the `preview` of a run in the pane's snapshot and its schema, the prose
  of `watch` and `status --pane`, `context`'s line.
- `land`: an unsigned sign-off item is pushed until it is green, then
  shown and held (`preview::ask`), only where it lands by pull request and
  the project names `land.pr_ready`; otherwise it is held as before.
  `merge.rs` holds only an item not signed off at the pushed patch.
  `sign-off` refuses a patch other than the one shown, and restores.

**Known failing**
Of the unit tests and `tests/land.rs`, `tests/landed.rs` (683 of 685 pass;
the other integration tests, the doctests and `cargo deny` weren't run):
- `a_sign_off_item_is_pushed_and_never_merged` (`tests/land.rs`) asserts
  the old rule: signed off, the item now merges through `land.merge`. It
  is to assert both, unsigned never merged and signed merged.
- `deadline::tests::no_child_is_waited_for_without_a_deadline` refuses the
  whole wait in `preview.rs`'s `serve`. It is the detached process that
  runs `land.preview` until it is taken down. Bound it, or move the wait
  to `detach.rs`'s one allowed place; don't just loosen the guard.

**Next**
1. Fix those, then tests in `crates/shuyi-crew/tests/land.rs` on
   `merging(name, to, merge)`, one per acceptance criterion. A crash is
   simulated with `SHUYI_CREW_PREVIEW_KILL=loading` (debug builds): exit
   86 after `state.json` is written. The fixture needs a
   `studio/.claude-plugin/plugin.json` named `shuyi-studio`, and a folder
   to stand for the live mod, given with `preview --mod`.
2. The mod: send `preview --mod <$.plugin.root>` at `session.start` when
   the chat conducts and in `skill.prompt`, only for a root under
   `/dev-mods/`; ignore an older program's error. `Run.preview?` in
   `studio/types/index.d.ts`; the pane's "look at this" row with one
   action (a link where `url` is set). Every new Button needs its press
   tested. `claude plugin test studio`.
3. Worker brief (`conduct.rs` and the conduct skill's
   `references/worker-brief.md`, kept the same by a guard), `SKILL.md`,
   `course.md`, `journal-events.md`: land again once green, say "it's
   loaded" in one line, `sign-off` then `land` on the yes, `preview
   --decline` on the no. `preview` in `allowlist.rs` if the brief names it.
4. Docs: `docs/land.md` (`preview.rs` cites its section *The user's
   look*, not written yet), `shuyi-crew-ron.md`, `live-state.md`,
   `course.md`, `status.md`, `studio-plugins.md`; `changelog/0166.md`.
5. Rule 9's checks, the claim, the pull request.

**Learned**
- Main's saved files are kept in the store, not beside the mod folder as
  the steps suggest: a second copy under `dev-mods/` loads as a mod. To be
  named in the completion notes.
- The live folder holds files of the harness that git doesn't
  (`.claude-plugin/types`, `tsconfig.json`): only paths git tracks are
  written or removed.
- Agreed: 0238 lands after this one (its pull request 216 is a draft);
  0055 has no order, the second to land merges `main`, and it shared
  `journal-schema`, `store.rs`, `status.rs`, `config.rs`, both schemas.

## Completion notes

*(Filled in by the session that completes the ticket.)*
