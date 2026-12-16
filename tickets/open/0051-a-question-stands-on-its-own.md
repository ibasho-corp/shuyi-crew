---
id: "0051"
title: "A question stands on its own: it carries what led to it, what each answer does, when and where it was asked, and the needs-you card shows that and goes back to the turn that asked it"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["3751", "0046"]
nick_input: none
completed:
---

# 0051 — A question stands on its own

## Context

Nick, 2026-12-15, in plain Claude Code: a long session ended a turn on
a question ("Wait for 3996's fix, or re-run the Windows recording
now?"). Hours later the sidebar's hover shows that question, but not
what led to it: the context is far up the chat, and the question names
a bare ticket id. Finding where it was asked means scrolling a long
transcript.

What is planned covers the question but not its context. 3751 makes a
waiting item's question data: `shuyi work questions --json` gives the
question, its revisions' whys and the items its answer frees. 0046's
needs-you card shows that answer, and the band's "1 needs you" pill
and a toast point at it. None of them says, in words that stand alone,
what happened, what each option does, how long it has waited, or where
in which chat it was asked. 0046's thread buttons already open another
run's session where the harness lets a mod, which is the jump this
ticket reuses.

## Nick input

None.

## Scope

**In:**
- **The question file carries its context.** 3751's question file
  (`wait --question <file>`) gains, required:
  - `context`: at most three sentences, in plain words, of what
    happened and what is held until the answer;
  - for each option, `effect`: what happens if it is chosen.

  `wait` refuses a file without `context` or with an option without an
  `effect`, naming the field, in the CLI's words.
- **Where and when.** The `waiting` event records the run's harness
  session id and, where the harness gives one, the turn or message id
  that posted it (`asked_in`), with the event's own time. The planner
  stays pure: the time is the journal's, read by the CLI, never a clock
  in `shuyi-crew-plan`.
- **Ids carry their titles.** `questions --json` adds, for each ticket
  id the question, context or effects name (`NNNN`, `engine#NNNN`,
  `game#NNNN`), the id and its title from the ticket's file or the
  command the project's `shuyi-crew.ron` names; an id it can't resolve
  is listed with `title: null`, never dropped. It parses no project
  file of its own (AGENTS.md rule 4).
- **The card shows it.** 0046's needs-you card draws, above the
  question: the context; under it, each option with its effect; a line
  "asked 3 h ago by <group>"; and each named id with its title on
  hover. The toast and the band's pill carry the context's first
  sentence.
- **Go back to where it was asked.** A button on the card opens the
  asking session at the turn that asked it, where the harness lets a
  mod do so; where it opens only the session, it opens the session;
  where neither, it puts `open the session of <group>` in the chat, as
  0046's thread buttons do (checked on the day; the completion notes
  record which).
- **No unposted closing question.** In a repository with a
  `shuyi-crew.ron`, the plugin's `Stop` hook, through `shuyi-crew hook
  claude-code stop` (0044), blocks the end of a crew run's turn whose
  last message ends in a question to the user while the run has no
  posted `waiting` event for it, with a reason telling the agent to
  post it with `wait` (context and effects included). Fail-open holds:
  outside a crew project, or on any error of its own, the hook exits 0.

**Out (do not do):**
- Claude Code's own sidebar hover and suggestion chips: the harness's,
  not ours.
- Questions of sessions that are not crew runs.
- Codex's forms: **either order with 0048**: if 0048 is done, this
  ticket adds the context, effects and ids to its forms; if not, 0048
  draws them.
- Answering: unchanged, through the chat (0046) and one `answered`
  event (3751).

## Implementation steps

1. Add `context` and per-option `effect` to the question file's schema
   and refuse a file without them in `wait`.
2. Record `asked_in` on the `waiting` event from the hook's or run's
   harness session; return it with the event's time and the resolved
   ids in `questions --json`; update its schema.
3. Draw the context, effects, age, ids and the go-back button in
   0046's card; carry the first sentence into the toast and pill.
4. Add the `Stop` hook's check to `shuyi-crew hook claude-code stop`
   and name it in the plugin's hooks file.
5. Update `docs/` where the question file and `questions --json` are
   described.

## Acceptance criteria

- [ ] `wait --question` refuses a file with no `context`, and one with
      an option that has no `effect`, naming the field.
- [ ] `questions --json` on a fixture gives each waiting item's
      context, effects, `asked_in`, its posting time and every named
      id with its title (`null` for one it can't resolve).
- [ ] The needs-you card shows the context, effects, "asked … ago by
      …" and the ids' titles, and its go-back button reaches the asking
      session (the notes record how far: turn, session or chat line).
- [ ] A crew run whose turn ends on an unposted question is stopped
      by the `Stop` hook with the reason; the same in a repository
      without `shuyi-crew.ron` exits 0 and does nothing.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the question file's validation (missing `context`, missing
  `effect`); id extraction from text, all three forms.
- Integration: `questions --json` on a fixture journal with a posted
  question naming a resolvable and an unresolvable id; `hook
  claude-code stop` on a turn ending in an unposted question, a posted
  one, and outside a crew project.
- The mod: the card's render from a fixture snapshot, by the method
  0046 uses for its own.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
