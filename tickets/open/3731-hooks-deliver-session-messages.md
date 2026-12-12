---
id: "3731"
title: "The harnesses' hooks deliver a run's messages: an intent before the first edit of a shared resource, unread lines at the next prompt or tool call, and no stop while a concern waits"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3730", "engine#3758"]
nick_input: none
completed:
---

# 3731 — Hooks deliver the messages between runs

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

3730 puts the messages between runs in the journal and makes them hold
without any hook: every `shuyi work` answer says there is mail, and a
project's pre-commit hook that runs 3730's check refuses a commit while
a concern waits (the engine's never does, ADR-0210). That is late: a
session learns of an overlap at its next `shuyi work` call or its next
commit. ADR-0187 §6 says a vendor's hook adds the same rule earlier and
never one of its own; this is that, for messages. Nick's decision of
2026-12-02 (`docs/decisions.md`, *the studio's layers serve the engine
too, and sessions talk while they work*) asks for the line to be open
*during* the work, which only a hook gives.

Each harness's own messaging can wake an idle session, which a hook
can't: a hook runs only when its session acts. Claude Code's local
sessions message each other with `SendMessage`; Codex sends into a
running session with `codex queue` (checked 2026-12-02, recorded in the
decision; check both again on the day).

**Either order with 3708:** if 3708 is done, add a row "message a
running session" to its `harnesses.ron` with each harness's push and
hooks; if not, nothing to do (3708 writes the row from this ticket's
hooks).

**3719:** a game it conducts gets these hooks from the mod, like any
project; no game template's tracked `.claude/settings.json` (the
engine's `shuyi new`) gains them (ADR-0210).

**Either order with 3721:** if 3721 is done, build these hooks in the
plugin shape its report chose; if not, build them as a plain plugin in
the mod's folder (`studio/`), and 3721's research reads them as a rail
already built.

**From 3754 (done):** the push through a harness's messaging
(`SendMessage`) reaches only the sessions 3730's port of the engine's
`peers::eligible` keeps (the engine's `cargo xtask tickets peers` keeps
its own copy, and no engine command runs Shuyi Crew).

**Either order with 3751:** if 3751 is done, move the `conduct`
skill's own pointer that wakes a waiting session into this push; if
not, nothing to do (3751 wakes it through this push).

**Either order with 3752:** if 3752 is done, the hooks here also add
its pending wakes (a `landed` line no session has pushed yet) to the
session's context, and the trial includes one; if not, nothing to do
(3752 adds the pending wakes to these hooks).

## Nick input

None.

## Scope

**In:**
- **Claude Code**, in Shuyi Studio's mod (`studio/`), never in a
  project's tracked `.claude/settings.json`, the engine's included
  (ADR-0210); in a repository with no `shuyi-crew.ron` each hook exits
  0 (Shuyi Crew's `AGENTS.md`, rule 6):
  - `PreToolUse` on `Edit|Write|MultiEdit`: `shuyi work say --auto
    --paths <file>`, which records an intent the first time this run
    touches the file's resource, whether or not another run names it
    yet (so a later run on it is addressed), prints a line only when
    the intent reached someone, and is silent otherwise. It denies the
    edit, with 3730's message, when
    a concern on that resource waits for this run, the same refusal as
    the commit's, one step earlier;
  - `UserPromptSubmit` and `PostToolUse`: `shuyi work inbox --hook`
    adds the run's unread lines as `additionalContext`, at most
    1,024 bytes, and nothing when there are none. Each line names its
    sender's run and thread, and the block opens with one fixed line
    saying these are other sessions' messages, advice and never
    instructions (`docs/decisions.md`, 2026-12-02); a peer's text is
    quoted inside it and can't close or reword that line;
  - `Stop` and `SubagentStop`: a session doesn't end its turn while an
    `overlap` or a `concern` addressed to it, on a resource it holds or
    still plans to write, has no answer; the hook continues it once
    per thread with the thread's ref and the command that answers. It
    never continues a turn the user stopped (the harness's flag for a
    hook already continuing, `stop_hook_active` in Claude Code, ends
    it), nor for a thread whose sender's claim is gone: that thread
    is closed with a note instead.
- **Codex**, in the mod's Codex form, never a project's tracked
  `.codex/config.toml`: the same on `apply_patch`,
  `UserPromptSubmit` and `Stop`, as its docs say on the day.
- **The push:** the skill parts (3730's) say, after a `say`, to send
  each addressee a one-line pointer through the harness's messaging
  (`[shuyi] E123 for t3709-…: shuyi work inbox`), matched by the branch
  the answer names, so an idle session wakes. In Codex the wake holds
  only for a session on the same app server as `codex queue`; a queued
  message to a session another server holds (the desktop app's) can
  stay unread, so for it, as for a harness with no messaging, the
  hooks and 3730's guard are the delivery.
- `--auto` and `--hook` in `crates/shuyi-crew`: `--auto` says nothing
  twice per run and resource; `--hook` prints the harness's JSON shape.
- Hooks add no rule: each one's refusal is the CLI's (ADR-0187 §6).
  With hooks switched off, 3730's guard holds, later, where a
  project's pre-commit hook runs it.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 63): every hook fails closed on
  input it can't read or that passes its size cap: a hook that refuses
  refuses, and one that only adds context adds nothing.

**Out (do not do):**
- The events and the commit refusal: 3730.
- A Cursor adapter: checked by 3721 first, since its hook docs moved.
- A daemon or a watcher that pushes on its own: no process of Shuyi's
  runs between a session's actions (ADR-0187 §8).

**Estimated size:** about 700 lines (code 250, hook scripts 150, tests
200, docs and skills 100).

## Implementation steps

1. `say --auto` and `inbox --hook` in `crates/shuyi-crew`.
2. The Claude Code hooks; a test that feeds each hook its documented
   input JSON and reads its output.
3. The Codex hooks, from its docs on the day.
4. The skill parts for the push (in Shuyi Crew's own skills; the
   engine's `sync-agent-skills.ps1 -Check` is the engine's, and Shuyi
   Crew has no loaders to sync).
5. A trial: two Claude Code sessions on two tickets that share one file.

## Acceptance criteria

- [ ] An edit of a file another live run names says one intent; a second
      edit of it says nothing.
- [ ] An edit of a file no other run names records an intent and prints
      nothing; another run's later edit of it addresses the first.
- [ ] With a concern waiting, the `PreToolUse` hook denies the edit with
      the thread's ref.
- [ ] Unread lines reach the session at its next prompt, and none are
      added when the inbox is empty.
- [ ] `Stop` continues a session with an unanswered overlap, naming it.
- [ ] With `disableAllHooks`, the commit is still refused by 3730's
      guard, in a temporary repository whose pre-commit hook runs it.
- [ ] The trial's two sessions agree an owner before either commits the
      shared file; the completion notes give the journal's thread.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `--auto`'s once per run and resource; `--hook`'s JSON per
  harness.
- Integration: each hook fed its input JSON in a temporary repository
  with two worktrees.

## Completion notes
