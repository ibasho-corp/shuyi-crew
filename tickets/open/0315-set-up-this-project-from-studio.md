---
id: "0315"
title: "\"Set up this project\" in Studio writes the project's shuyi-crew.ron with one press, only where the person opened Studio"
type: feature
milestone: "0.6.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0315 — "Set up this project" in Studio

## Context

Nick asked on 2027-01-01 whether Crew should be something each project
ships, or one install for his whole Claude desktop app with nothing to
configure per project. The answer: Studio is installed once for the app and
installs Crew itself (0115), and a project opts in with a small
`shuyi-crew.ron` at its root. That file is still written by hand. He said yes
to a button in Studio that writes it, so adding a project is one click too.

**What is there**, read at 424bdc8c:

- `shuyi-crew init game` (0111, 0116) asks nothing. It writes a fixed
  `shuyi-crew.ron` whose commands are Shuyi Crew's own (`ready`, `touches`,
  `overlaps`, with `checks: []`), the `work/` and `decisions/` folders, and
  the lines of `.claude/settings.json` that offer Studio to teammates. It
  refuses where a file is. It writes in the folder it is run in, git
  repository or not. `init studio` writes those settings alone. There is no
  template for a project that isn't a game.
- The commands of that file read `work/W-NNNN.md`, and answer "No work item
  is ready." where there is no `work/` folder. Nothing in them is a game's.
- Without the file, `session.start` in `studio/hooks/register.tsx` stops at
  `crewRoot`: no `/studio` command, no pane, no band, no `shuyi-crew` run
  (0108, held by two tests of `pane.test.tsx`).

**Decided here:**

- **Where the button lives: in the pane that `/studio` opens.** `/studio` is
  registered in every session. In a project without the file it opens the pane
  with one short text and the button. Nothing else shows there: no band, no
  toast, no pane that opens by itself. So only a person who goes to Studio
  sees it, and `AGENTS.md` rule 6 holds: until `/studio` is typed the mod
  reads and runs what it does today and changes nothing. Rule 6 gets one
  clause that says so, as "every hook does nothing" is no longer the whole of
  it: a typed `/studio` is answered.
- **What the file holds: the same text in every project** (rule 4: no look at
  the project's code, its `shuyi.ron`, its assets or its folders). `items`,
  `footprint` and `conflicts` are Crew's own work item commands, which work in
  any project at once. `checks` is `[]`, and `land` is left at its default.
  Comments say what each line is for, and what to change where the project
  lists its work in another way or lands by pull request.
- **What is missing is filled in by a chat.** A second press puts a request in
  the prompt box, for the person to send. The chat may read the project, as it
  does for any work; Crew doesn't.
- **It doesn't commit.** The file is the person's to read and commit. Until it
  is on the main branch, a new worktree doesn't have it and `land` refuses,
  so the answer says to commit it.
- **One ticket**, not two: the command is small, and what it must answer is
  decided by the button.

## Nick input

**Sign-off:** in a project that has no `shuyi-crew.ron`, type `/studio`. Look
at the text and the button, press it, and look at what the pane says after.
Then open a chat in another such project and check that Studio shows nothing
there. Comment on the words and on where the button is.

## Scope

**Touches:** `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/game_cmd.rs`, `crates/shuyi-crew/src/init_cmd.rs`, `crates/shuyi-crew/tests/init.rs`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `studio/README.md`, `docs/shuyi-crew-ron.md`, `docs/studio-plugins.md`, `docs/schemas/init.v1.json`, `AGENTS.md`, `changelog/0315.md`

**In:**
- **`shuyi-crew init project [--json]`**, which needs no `shuyi-crew.ron`:
  - It writes `shuyi-crew.ron` at git's top level of the folder it is run in,
    and nothing else: no folder, no settings, no commit, nothing staged.
  - It prints the file's path, what is missing (`checks`: the project's own
    build and tests) and that the file is to be committed. `--json` answers
    the same as `init` v1, with its schema: the path, and each missing field
    with its plain words.
  - Each refusal exits 1, writes nothing and says why in one line: a
    `shuyi-crew.ron` is there, whatever is in it (made with `create_new`, so
    one written meanwhile is never replaced); the folder is in no git
    repository (it never runs `git init`); the file can't be written.
  - `tickets/` or any other folder of the project changes nothing in what it
    writes or says.
- **Studio**, which holds no rule of its own:
  - `/studio` is registered at every session's start. In a project without the
    file it opens the pane, which draws the card below only in a chat where
    `/studio` was typed.

| The pane, after `/studio` | Text | Button |
|---|---|---|
| no file | "Shuyi Crew isn't set up in this project." | *Set up this project* |
| no file, and Crew is missing or older than Studio | the band's words for it | the band's *Install* or *Update Shuyi Crew*, then the row above |
| not in a git repository | "This folder isn't a git repository, so Shuyi Crew can't work here." | none |
| just set up | "Wrote shuyi-crew.ron. Missing: this project's checks. Commit the file to keep it." | *Fill in the rest* |
| refused | Crew's line | *Try again* |

  - *Set up this project* runs `shuyi-crew init project --json`. Once it
    wrote, the studio starts in that chat with no restart, as it does where
    the file was there from the start.
  - *Fill in the rest* fills the prompt box and sends nothing: "Fill in
    shuyi-crew.ron for this project: its checks, and how it lists its work if
    not in work/."
  - The pane's rule that it draws no file path has this one file's name as its
    exception, and the test that holds it says why.
- The docs: `docs/shuyi-crew-ron.md` (the command and the file it writes),
  `docs/studio-plugins.md` and `studio/README.md` (`/studio` without the file),
  and the clause in `AGENTS.md` rule 6.

**Out (do not do):**
- A band, toast, badge or setting that offers the set-up in a project where
  nobody typed `/studio`, or a list of the person's projects.
- Guessing a project's commands, or asking for them in a form.
- Committing, `git init`, or offering Studio to teammates (`init studio`).
- Changing what `init game` writes or refuses, or undoing a set-up.
- Codex and Grok Build.

## Implementation steps

A suggested plan.

1. `init project`, its text beside `GAME_RON`. Share the "never replace" write
   with `init game` rather than copy it.
2. Register `/studio` before `crewRoot` is asked. `command.run` without an
   `active` project looks once: git's top level, the file (one written since
   the start starts the studio), `shuyi-crew --version`.
3. The card, behind a mark in the chat's state that only `command.run` sets. It
   is read through the engine, as `cli` is, or a pane drawn early stays blank
   (0109).
4. The press: `startPress`, as the install's. Then what `session.start` does
   once it has found a root, moved into one function that both call.

## Acceptance criteria

- [ ] In a repository without the file, until `/studio` is typed: no band, no
      pane, no toast, no `shuyi-crew` run, no file written, and every settings
      hook exits 0 and prints nothing. The only thing new is that `/studio` is
      in the command list.
- [ ] `/studio` there draws the card and writes nothing. Only the press writes.
      A project where nobody presses it has no changed or new file.
- [ ] The press writes one file and the studio starts in the same chat. `git
      status` shows that file, untracked, and nothing else.
- [ ] The file it writes is read without an error, `shuyi-crew plan` says that
      nothing is ready, and after `shuyi-crew new work <title>` it offers that
      item, in a repository with no `work/` and no `tickets/` folder.
- [ ] The file is the same, byte for byte, in an empty repository and in one
      with a `Cargo.toml`, a `shuyi.ron` and a `tickets/` folder.
- [ ] Where a `shuyi-crew.ron` is, a broken one too, `init project` exits 1 and
      the file is unchanged. In a folder in no git repository it exits 1 and
      makes nothing, no `.git` either.
- [ ] Run in a subfolder or in a linked worktree, it writes at that checkout's
      top level and prints that path.
- [ ] Each row of the card's table is a test on the desktop surface, and *Fill
      in the rest* fills the prompt box and sends nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/init.rs`: what it writes, each refusal, the
  subfolder, the worktree, `--json` against its schema.
- `studio/tests/pane.test.tsx`: the card's rows, the press, and the two tests
  of 0108, which now expect `/studio` in the command list and still nothing
  else.
- Once by hand in the real desktop app, in a new repository: `/studio`, the
  press, the studio on (in the completion notes).

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
