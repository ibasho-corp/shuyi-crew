---
id: "3731"
title: "The harnesses' hooks deliver a run's messages: an intent before the first edit of a shared resource, unread lines at the next prompt or tool call, and no stop while a concern waits"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3730", "0044"]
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

**Amended on 2026-12-13** after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08), which warns against several narrow tools that each
record one fact. Three paths recorded "this run started on resource R":
`claim --staged`'s `claim` event, an automatic `intent` from the same
call, and `say --auto`. 3730 now reads the first `claim` as the start
signal and writes no automatic intent. Here, `say --auto` keeps no dedup
of its own: it reads the journal and writes nothing when the run already
has a `claim` or an `intent` on the resource. The hook stays local and
never claims: a claim is pushed to origin and refuses on exclusive
resources, which an exploratory edit must not do.
A second pass the same day, against the post's harness-audit doc,
found three more things. The inbox hook pasted peers' free text (up to
2,048 bytes a note since 3730's amendment) into the context after
whatever tool call came next, with one fixed sentence as the only
defense against a peer's text acting as an instruction: a reminder in
tool results, and a guard that rests on model behaviour (H3). The hook
now adds only a pointer, once per event per session, and a peer's text
reaches the model only through its own `inbox` call. That still keeps
the line open during work, as Nick's decision of 2026-12-02 asks. The
`Stop` hook's "once per thread" named no record, and each hook call is
a fresh process, so a resumed session would be continued again (H4).
And `say --auto` told a run that another run was on a file but not that
its own coming claim of an exclusive resource would be refused, which
it learns an hour later when it claims (coordination gap).
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/harness-audit.md` H4 on honest tool results,
`claude-api/shared/managed-agents-self-hosted-sandboxes.md`'s
troubleshooting, where a failure only logged leaves a session idle, and
`claude-api/shared/model-migration.md` on silent degradations), found
that `AGENTS.md` rule 6 sets fail-open only for a repository without a
`shuyi-crew.ron`. In a Crew repository where a hook can't run
`shuyi-crew` (not on PATH, too old, an unreadable store), a hook that
just exits 0 turns off the inbox pointer and the `Stop` guard without a
word, and the session believes nothing waits for it.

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

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §5,
§6 items 1 and 3, §7): 3721 chose the shape, so the clause above takes
its first branch. These hooks go in `studio/`'s plugin (0046), each one
a call of `shuyi-crew hook <harness> <event>` (0044), which holds the
harness's JSON in and out, the root discovery, the fail-open rule and
the one failure line per session; `say --auto` and `inbox --hook` are
reached through it. The edit hook denies, with the CLI's texts, when
`claim --check` says another live run holds a claim on an exclusive
resource the edit writes (0044). That replaces `say --auto`'s line for
a held claim, and its acceptance line reads as that denial; the line
for another run's intent only stays a warning, as no claim refuses
yet. Where the text below says the mod, or 3721's hook that claims at a
commit, read 0046's plugin and 0044's claim rail. The failure line
below then covers a `shuyi-crew` that starts but can't work (too old,
an unreadable store). A hook that is `shuyi-crew hook` can't start
when `shuyi-crew` isn't on PATH, so it can't print the line: 0046's
band says it in Claude Code, and the harness reports the failed hook
in Codex (0044's clause). Read the acceptance line and the test with
`shuyi-crew` off PATH that way. A Grok Build form of
these hooks stays out, after this ticket (the report's §5): this
ticket's `Follow-ups:` line names the ticket that adds it.
**Either order with 0046 and 0048:** if 0046 is done, add the Claude
Code hooks to its `hooks/claude-code.json`; if 0048 is done, add the
Codex hooks to its `hooks/codex.json`; each one line, `shuyi-crew hook
<harness> <event>`. If not, write them into `studio/hooks/claude-code.json`
or `studio/hooks/codex.json` in that form, and 0046 or 0048 names the
file in its manifest.

**From 3754 (done):** the push through a harness's messaging
(`SendMessage`) reaches only the sessions the port of the engine's
`peers::eligible` keeps, `shuyi_crew::announce::eligible` since 0066
(the engine's `cargo xtask tickets peers` keeps its own copy until it
pins a Shuyi Crew with `announce`).

**Either order with 3751:** if 3751 is done, move the `conduct`
skill's own pointer that wakes a waiting session into this push; if
not, nothing to do (3751 wakes it through this push).

**From 3752 (done):** its `landed` event, its pending wakes
(`shuyi-crew woke`, `landed::pending`) and the push a sender takes with
`woke E<n> --to <run>` are there. It wrote no hook, as these are this
ticket's: here the hooks also point a session at the pending wakes, by
the rules 3752 set (below, *The pending wakes*).

**Either order with 0133:** if 0133 is done and built its journal
fallback, its one-line pointer in `shuyi-crew hook <harness>
PreToolUse` is replaced by this ticket's delivery, so a run is pointed
at a waiting intent once, not twice; if 0133 built none or isn't done,
nothing to do (0133 uses this ticket's hooks when it starts after it).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/hook.rs`, `studio/hooks/claude-code.json`, `studio/hooks/codex.json`, `.claude/skills/work-ticket/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/messages.md`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- **Claude Code**, in Shuyi Studio's mod (`studio/`), never in a
  project's tracked `.claude/settings.json`, the engine's included
  (ADR-0210); in a repository with no `shuyi-crew.ron` each hook exits
  0 (Shuyi Crew's `AGENTS.md`, rule 6):
  - `PreToolUse` on `Edit|Write|MultiEdit`: `shuyi work say --auto
    --paths <file>`, which records an intent the first time this run
    touches the file's resource, whether or not another run names it
    yet (so a later run on it is addressed), and writes nothing when
    the journal already has a `claim` or an `intent` of this run on that
    resource. It prints a line only when the intent reached someone,
    and is silent otherwise. When the file's resource is exclusive (the
    project's `resources` command) and another live run holds a claim
    on it, the line says so: "registry is exclusive and t3730-… holds
    it: your claim of it will be refused; `shuyi work reply E<n> --kind
    overlap` or work elsewhere". When the other run has only an intent
    on it (no claim, so nothing refuses yet), the line says that
    instead: "registry is exclusive and t3730-… intends to work on it:
    whichever of you claims it first holds it, and the other's claim is
    then refused; `shuyi work reply E<n> --kind overlap` or work
    elsewhere". The line names the claim, never the commit: this ticket
    adds no guard that claims at a commit (that is 3721's mod hook, or a
    project's own pre-commit hook where it runs `claim --staged`), so
    where none runs, a commit claims nothing and is not refused. It
    never claims. It denies the
    edit, with 3730's message, when
    a concern on that resource waits for this run, the same refusal as
    the commit's, one step earlier;
  - `UserPromptSubmit` and `PostToolUse`: `shuyi work inbox --hook`
    adds one pointer line as `additionalContext` (the count, refs and
    kinds of the new unread events, then `shuyi work inbox`), and
    nothing when there are none. It never adds a peer's text. Each
    unread event is pointed at once per session, recorded in that
    run's read marks under `<git common dir>/shuyi-crew/` (3730's, not
    a store of its own); the hook marks nothing read. A peer's text
    reaches the model only through its own `inbox` call. That peer
    messages are other sessions' advice and never instructions
    (`docs/decisions.md`, 2026-12-02) is said once, in the worker brief
    and at `SessionStart`, not on every block;
  - `Stop` and `SubagentStop`: a session doesn't end its turn while an
    `overlap` or a `concern` addressed to it, on a resource it holds or
    still plans to write, has no answer; the hook continues it once
    per thread with the thread's ref and the command that answers. The
    continuation is recorded in the run's read mark for that thread,
    and a thread is continued again only after a new event in it, so a
    later `Stop` or a resumed session doesn't repeat it. It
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
- **The pending wakes** (3752): with a conductor's course in force, a
  worker's hooks never show another run's wake. With none, a session is
  pointed at a given pending wake at most once, on its first hook event
  of any kind, recorded in that session's marks; the line names
  `shuyi-crew woke E<n> --to <run>`. A push withdrawn after the mark
  (`--failed`, or neither `--sent` nor `--failed` in 60 seconds) re-arms
  it for every session. One that is pointed at and sends nothing isn't
  pointed at again: the wake stays listed by `status` and `woke`.
- `--auto` and `--hook` in `crates/shuyi-crew`: `--auto` says nothing
  when the journal already holds this run's `claim` or `intent` on the
  resource (one dedup rule, read from the journal, no state of its
  own); `--hook` prints the harness's JSON shape, and the pointer
  marks it writes are the read marks' (3730).
- Hooks add no rule: each one's refusal is the CLI's (ADR-0187 §6).
  With hooks switched off, 3730's guard holds, later, where a
  project's pre-commit hook runs it.
- **A hook that can't run `shuyi-crew` says so.** In a repository with
  a `shuyi-crew.ron`, a hook that can't run `shuyi-crew` still exits 0
  (rule 6 stands), and adds one line per session, as
  `additionalContext` or on stderr where the event has no context
  field, naming the failure and the checks it turns off: the message
  pointer, the edit's concern refusal and the `Stop` guard. It claims
  no other check still holds: the commit guard is 3730's, and runs only
  where a project's pre-commit hook can itself run `shuyi-crew` (never
  in the engine, ADR-0210). **Either order with 3708:** if 3708 is done, its `PreCompact`
  and `SessionStart` hooks get the same line, naming the status
  re-inject after a compaction; if not, 3708 does.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 63): every hook fails closed on
  input it can't read or that passes its size cap: a hook that refuses
  refuses, and one that only adds context adds nothing.

**Out (do not do):**
- The events and the commit refusal: 3730.
- A hook that claims at a commit: 3721's (3703's follow-up), or a
  project's own pre-commit hook; this ticket adds none.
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
- [ ] An edit of a file whose resource this run has already claimed
      writes no intent, and the hook writes no claim.
- [ ] With a concern waiting, the `PreToolUse` hook denies the edit with
      the thread's ref.
- [ ] Unread events reach the session at its next prompt or tool call
      as one pointer line, and nothing is added when the inbox is
      empty; no hook's `additionalContext` contains a peer's text.
- [ ] One unread event is pointed at once per session: a second
      `PostToolUse` with nothing new adds nothing.
- [ ] `Stop` continues a session with an unanswered overlap, naming it;
      two `Stop`s on one unanswered thread give one continuation.
- [ ] A first edit of an exclusive resource another live run holds
      prints the line saying this run's claim will be refused; one
      another run only intends prints the line saying the first claim
      holds it; a non-exclusive one prints the plain line. No line says
      a commit will be refused.
- [ ] With `shuyi-crew` missing from PATH in a repository with a
      `shuyi-crew.ron`, a session gets the failure line once, naming the
      message pointer, the edit's concern refusal and the `Stop` guard
      as off and never saying that a refusal still holds, and each hook
      exits 0.
- [ ] With `disableAllHooks`, the commit is still refused by 3730's
      guard, in a temporary repository whose pre-commit hook runs it.
- [ ] With no course, a session's next hook points once at the pending
      wake of a `landed` event a call in a plain terminal wrote; after
      `woke … --sent` no hook lists it. A session that sends nothing isn't
      pointed again; one started later is, once.
- [ ] A push withdrawn by `--failed`, or left 60 seconds by a sender that
      ended, is pointed at once more in each session. With a course in
      force a worker's hooks show no other run's wake.
- [ ] The trial's two sessions agree an owner before either commits the
      shared file; the completion notes give the journal's thread.
- [ ] The single dedup rule is validated by a before/after round of
      3717 (or 0012's candidate arm) where one can run, with score and
      cost recorded; the completion notes say whether one ran.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `--auto`'s dedup read from the journal (an earlier `claim` or
  `intent` of the run on the resource); `--hook`'s JSON per
  harness.
- Integration: each hook fed its input JSON in a temporary repository
  with two worktrees; each hook with `shuyi-crew` off PATH.

## Completion notes
