---
id: "0051"
title: "A question stands on its own: it carries what led to it, what each answer does, when and where it was asked, and the needs-you card shows that and goes back to the turn that asked it"
type: feature
milestone: "Engine: studio"
model: sonnet-5.6 / gpt-6.1-terra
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

**Touches:** `crates/shuyi-crew/src/questions.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/hook.rs`, `studio/hooks/claude-code.json`, `studio/mod/`, `docs/waiting.md`, `crates/shuyi-crew/tests/questions.rs`

**In:**
- **The question file carries its context.** 3751's question file
  (`wait --question <file>`) gains, required:
  - `context`: at most three sentences, in plain words, of what
    happened and what is held until the answer;
  - for each option, `effect`: what happens if it is chosen.

  `wait` refuses a file without `context` or with an option without an
  `effect`, naming the field, in the CLI's words. It also refuses a
  file whose question, context or an effect names a ticket id
  (`NNNN`, `engine#NNNN`, `game#NNNN`) that the project's own
  `context.item` command ([`docs/context.md`](../../docs/context.md))
  gives no title for, naming the id: an id of another project, or one
  that doesn't exist, is written in words instead.
- **Where and when.** The `waiting` event records the run's harness
  session id and, where the harness gives one, the turn or message id
  that asked it (`asked_in`). `questions --json` returns the `waiting`
  event's time as `asked_at` and, when the question is posted, its
  `posted` event's time as `posted_at` (the same time when `wait`
  posted it at once; later when the limit of three or hands-off held
  it, 3751). The card's age counts from `posted_at`: the person could
  not have seen it before. The planner stays pure: the times are the
  journal's, read by the CLI, never a clock in `shuyi-crew-plan`.
- **Ids become their titles.** `questions --json` adds, for each
  ticket id the question, context or effects name, the id and its
  title, from the project's `context.item` command only, run with
  `{id}` the id, never from a file the CLI reads itself (AGENTS.md
  rule 4). With `wait`'s refusal above, every named id has one.
- **The card shows it.** 0046's needs-you card draws, above the
  question: the context; under it, each option with its effect; and a
  line "asked 3 h ago by <group>". Each named id is drawn as its title,
  never as the id, so 0046's rule that no string the pane draws holds a
  ticket id stands. The toast and the band's pill carry the context's
  first sentence, ids drawn the same way.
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
  `waiting` event for it, with a reason telling the agent to record it
  with `wait` (context and effects included). Any `waiting` event will
  do, `posted` true or false: a question `wait` held, by hands-off or by
  the limit of three (3751), never blocks the stop, or the hook would
  block every stop of a hands-off run. Fail-open holds:
  outside a crew project, or on any error of its own, the hook exits 0.

**Out (do not do):**
- Claude Code's own sidebar hover and suggestion chips: the harness's,
  not ours.
- Questions of sessions that are not crew runs.
- Codex's forms: **either order with 0048**: if 0048 is done, this
  ticket adds the context, the effects and the ids drawn as titles to
  its forms; if not, 0048 draws them (its own clause names this
  ticket).
- Answering: unchanged, through the chat (0046) and one `answered`
  event (3751).

## Implementation steps

1. Add `context` and per-option `effect` to the question file's schema
   and refuse a file without them in `wait`.
2. Record `asked_in` on the `waiting` event from the hook's or run's
   harness session; return it with `asked_at`, `posted_at` and the ids'
   titles from `context.item` in `questions --json`; refuse an id
   without one in `wait`; update its schema.
3. Draw the context, effects, age, ids as titles and the go-back button in
   0046's card; carry the first sentence into the toast and pill.
4. Add the `Stop` hook's check to `shuyi-crew hook claude-code stop`
   and name it in the plugin's hooks file.
5. Update `docs/` where the question file and `questions --json` are
   described.

## Acceptance criteria

- [ ] `wait --question` refuses a file with no `context`, and one with
      an option that has no `effect`, naming the field.
- [ ] `wait --question` refuses a file naming an id `context.item`
      gives no title for, naming the id.
- [ ] `questions --json` on a fixture gives each waiting item's
      context, effects, `asked_in`, `asked_at`, `posted_at` (later
      than `asked_at` for one the limit held) and every named id with
      its title.
- [ ] The needs-you card shows the context, effects and "asked … ago by
      …" counted from `posted_at`, draws each id as its title and no id
      anywhere, and its go-back button reaches the asking
      session (the notes record how far: turn, session or chat line).
- [ ] A crew run whose turn ends on a question with no `waiting`
      event is stopped by the `Stop` hook with the reason; one with a
      held `waiting` event (`posted: false`) is not; the same in a repository
      without `shuyi-crew.ron` exits 0 and does nothing.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the question file's validation (missing `context`, missing
  `effect`); id extraction from text, all three forms.
- Integration: `wait` on a question naming an id `context.item`
  can't resolve; `questions --json` on a fixture journal with a
  question posted at once and one the limit held, each naming an id;
  `hook claude-code stop` on a turn ending in a question with no
  `waiting` event, a held one, a posted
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
