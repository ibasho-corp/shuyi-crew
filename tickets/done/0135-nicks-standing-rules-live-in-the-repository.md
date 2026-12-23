---
id: "0135"
title: "Every standing rule Nick gave in chat lives in the repository with a guard that fails when it goes, a follow-up is a written ticket and never a placeholder, and the agent's memory notes that only repeat a guarded rule are removed"
type: feature
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0135 — Nick's standing rules live in the repository

## Context

Nick, 2026-12-20, when the conductor answered a new rule of his with
"I've saved it in memory as a standing rule", in his words: "again,
memory is fallible and not a deterministic thing, if possible I'd like
to trim our memory as much as possible and put into our real guardrails
and skills and mods and hooks etc as much as possible".

A memory note is read by one agent, on one machine, when it thinks the
note bears on the task. A second session, another harness or a
compaction can miss it, and nothing fails when it does. `AGENTS.md`
rule 14 already says it for bugs: "A sentence in a skill or the notes
is not a guard." This ticket applies the same to Nick's rules. Each
rule that today lives only, or also, in the coding agent's memory gets
a home in the repository, the most deterministic one that fits, in
this order:

1. a check that fails: `cargo xtask ticket-lint`, a test, a hook of
   Shuyi Studio;
2. a mod;
3. text in a skill or in `AGENTS.md`, with a test that fails when the
   line is removed, as 0114 did for the agreed-order draft
   (`xtask/tests/skills.rs`, its `PHRASES` and `FORBIDDEN` lists).

**The eight rules in memory on 2026-12-20, their homes and guards.**
"Confirm" means the worker checks the home and the guard are as said
here and changes nothing else.

| # | The rule | Home | Guard | Work here |
|---|---|---|---|---|
| 1 | CodeRabbit is on its free plan: one `review` per big PR, never `resume`, never a retry | `AGENTS.md` rule 10; `work-ticket` step 7 | none today | a phrase guard |
| 2 | Never usage-based pricing for any tool; a paid plan is flat per seat | `AGENTS.md` rule 10 | none today | a phrase guard |
| 3 | An agreed landing order makes the second PR a draft | `work-ticket` step 3, `conduct`, the announce step (0114, done) | `xtask/tests/skills.rs` (`AGREED_DRAFT`, `FORBIDDEN`), `announce/tests.rs` | confirm |
| 4 | "Main chat" is Nick's word for the conductor | nowhere but 0122's Context | none | one line in `AGENTS.md`, one in `conduct`, a phrase guard |
| 5 | A ticket Nick asks for mid-course is written by a sub-agent before the conductor's bookkeeping | 0122 (its *Off the thread*, with a test of the conduct skill) | 0122's | one line in `write-ticket`, a phrase guard |
| 6 | The main chat stays lean and prose only; a failure resolves where it happens and reaches it condensed | 0122 (its bound, its recorded wake turn, its two failure cases) | 0122's | none |
| 7 | Between overlapping items, whoever finishes first lands first, unless only a forced order gives a clean, safe merge without vast rework | 0125's Context (Nick's words) and Scope; 0052 | 0125's test that a speculative item lands before its edge's item with no draft and no hold; 0052's guard that no `Soft` edge holds a landing | confirm |
| 8 | A PR's follow-up is a written ticket with its id, never a `?<slug>` placeholder | `tickets/README.md` says the opposite today | the ticket lint accepts a placeholder today | the lint, the README, the template, two skills |

Rules 1 and 2 were to be confirmed only; the confirmation found their
text in `AGENTS.md` but no test that fails when it is removed, so this
ticket adds the two phrase guards, which is a few lines in an existing
table.

Rules 5 and 6 are 0122's (done) and are not written twice. Rule 7 is
carried by 0125 (done) and 0052 (open); this ticket doesn't wait on
0052, and only names which memory note becomes redundant when it
lands.

**Rule 8 today.** `tickets/README.md`, *Splitting*: "each `Follow-ups:`
item of a ticket the PR finishes starts with an id or a placeholder".
The lint's `--base` pass (`check_follow_ups` in
`xtask/src/ticket_lint.rs`, 0079) accepts `?<slug>`, `engine#?<slug>`
and `game#?<slug>` there. A placeholder on a finished ticket is a
promise nobody holds: the ticket is in `done/`, nothing reads its
notes again, and the follow-up is written only if someone remembers.
Nick's rule: the follow-up is written, in the same PR, and named by
its id. A placeholder in `blocked_by` is another thing and stays: it
sits on an open ticket, the planner reads it, and it keeps that ticket
from being ready until the id replaces it.

Builds on 0079 (the `Follow-ups:` check and the placeholder), 0114 (a
test that keeps skill text), 0122 (the conductor's context).

## Nick input

None for the PR. After it lands, removing the memory notes is the
conductor's, with Nick's yes in chat (Scope, the last bullet).

## Scope

**Touches:** `AGENTS.md`, `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/write-ticket/SKILL.md`, `studio/skills/conduct/SKILL.md`, `tickets/README.md`, `tickets/TEMPLATE.md`, `xtask/src/ticket_lint.rs`, `xtask/src/main.rs`, `xtask/tests/ticket_lint.rs`, `xtask/tests/fixtures/`, `xtask/tests/skills.rs`

**In:**
- **Rules 1 and 2, a guard.** `xtask/tests/skills.rs` reads `AGENTS.md`
  too and requires, with the test's own whitespace squashing: rule
  10's "never usage-based pricing for any tool", its "flat per seat",
  its "post `@coderabbitai review` once" and its "Never post
  `@coderabbitai resume`". `work-ticket` step 7 keeps its "once" and
  its "Never `resume`" by the same table. Each failure names the file,
  the phrase and this ticket.
- **Rule 3, confirm**: the three texts and the two tests are as 0114
  left them. Nothing changes.
- **Rule 4, one line each.** `AGENTS.md`, under *Who decides what*:
  "**Main chat** is Nick's word for the conductor: the chat that runs
  a course with the `conduct` skill." `studio/skills/conduct/SKILL.md`,
  near its top: the user may call this chat the "main chat"; it means
  the conductor. No rename anywhere: the docs, the skills, the journal
  and the commands keep "conductor". Both lines are required phrases
  in `xtask/tests/skills.rs`.
- **Rule 5, what 0122 lacks.** 0122 changes the conduct skill; a
  conductor that opens `write-ticket` directly still reads nothing
  about it. `write-ticket` gains one line before step 1: a conductor
  never follows this skill in its own chat, it starts a sub-agent that
  does (the `conduct` skill, 0122). A required phrase guards it.
- **Rule 6**: nothing here. 0122.
- **Rule 7, confirm**: when this ticket is worked, read whether 0125
  and 0052 are done. For each that is, check that the conduct skill and
  `docs/shuyi-crew-ron.md` say a speculative item lands when it passes
  and that the test it promised exists, and name the test in the
  completion notes. For each that isn't, the notes say the rule still
  waits on it. No text or test of theirs is written here.
- **Rule 8, the lint.** In the `--base` pass, a `Follow-ups:` item of
  a ticket the PR finishes that starts with a placeholder (`?<slug>`,
  `engine#?<slug>` or `game#?<slug>`) is an error: it names the
  ticket, the item, and what to do (write the ticket with
  `write-ticket` and start the item with its id). An item starts with
  `NNNN`, `engine#NNNN` or `game#NNNN`, or the line says `Follow-ups:
  none`. A follow-up that belongs to Shuyi Engine or the game and has
  no ticket there yet is a ticket of this repository that waits on it
  (`blocked_by: ["engine#?<slug>"]`), named by this repository's id.
  For this repository's id, the item's ticket must exist in `open/` or
  `done/`, as `blocked_by` already asks.
- **Rule 8, what stays.** A placeholder in `blocked_by`, the planner's
  `reason: "waits on <slug>, not yet a ticket"`, and a split-off
  ticket's blocker (`tickets/README.md`, *Blockers* and *Splitting*).
  Done tickets already on the base aren't read, so no ticket in
  `done/` is rewritten.
- **Rule 8, the words.** `tickets/README.md` (*Splitting*'s last
  sentence), `tickets/TEMPLATE.md` (the completion notes' "or a
  placeholder"), `xtask/src/main.rs` (the `ticket-lint` help),
  `ticket_lint.rs`'s docs, `work-ticket` step 5 ("Always a
  `Follow-ups:` line": each item a written ticket's id) and
  `write-ticket` step 6 say the new rule. `xtask/tests/skills.rs`
  requires the `work-ticket` sentence.
- **A rule given in chat goes into the repository.** `AGENTS.md` rule
  2 gains: a standing rule Nick gives in chat is work too; it goes
  into the repository by a ticket, to a check, a hook, a mod or
  guarded text in that order, and never only into an agent's memory.
  The conduct skill says the same for the conductor (the ticket is
  written off its thread, 0122) and `work-ticket` for a worker (it
  writes the ticket with `write-ticket`, or tells its conductor). The
  three sentences are required phrases.
- **The completion notes carry the table above, as it ended**: each
  rule, its home (file and section), its guard (the test's or the
  check's name), and the memory notes that only repeat it and are
  redundant once the guard is on `main`. On 2026-12-20 the store's
  list had `coderabbit-free-plan.md` (rule 1),
  `no-usage-based-pricing.md` (rule 2),
  `merge-order-enforced-by-draft.md` (rule 3) and the index line for
  rule 1; the conductor's brief to the worker names the notes for
  rules 4 to 8, since the worker can't read the memory store.
- **Removing the notes, after the PR lands, by the conductor and not
  the worker.** The conductor shows Nick the notes' list from the
  completion notes, and with his yes removes each note whose guard is
  on `main`. A note for rule 5 or 6 goes when 0122 is done, for rule 7
  when 0125 and 0052 are. This step is no acceptance criterion: no
  test can see the memory store.

**Out (do not do):**
- Renaming the conductor, or "main chat" in any command, journal field
  or file name.
- Anything 0122, 0125 or 0052 plans: the off-thread jobs, the prose
  bound, the condensing sub-agent, what a `Soft` edge does at landing.
- Refusing a placeholder in `blocked_by`, or changing `tickets graph`.
- Rewriting a `Follow-ups:` line of a ticket already in `done/`.
- A hook on the harness's memory tool. Its name and store differ per
  harness and per session, and a hook that guesses them fails silently;
  the guarded sentence in `AGENTS.md`, which every session reads, is
  the home.
- Reading, writing or deleting the memory store from the worker's
  session.

**Estimated size:** about 220 lines (code 40, tests and fixtures 110,
docs and skills 70).

## Implementation steps

1. The lint: refuse a placeholder in `check_follow_ups`, with its
   message; update the test that today expects a placeholder to pass,
   and add fixtures. Run the lint with `--base origin/main` first, to
   see that no ticket this PR finishes trips it.
2. The words for rule 8 in the README, the template, the help and the
   two skills.
3. The lines for rules 4 and 5 and for "a rule given in chat".
4. `xtask/tests/skills.rs`: `AGENTS.md` as a read file, and the
   required phrases for rules 1, 2, 4, 5, 8 and the chat rule.
5. Confirm rules 3 and 7, and write the table into the completion
   notes.

## Acceptance criteria

- [x] `cargo xtask ticket-lint --base <rev>` fails a ticket the PR
      moves to `done/` whose `Follow-ups:` line has an item starting
      `?<slug>`, `engine#?<slug>` or `game#?<slug>`, naming the ticket
      and the item and saying to write the ticket and use its id; it
      passes the same line with ids, and `Follow-ups: none` (a test
      each, with fixtures).
- [x] The same pass fails a `Follow-ups:` item whose id of this
      repository is no ticket in `open/` or `done/` (a test).
- [x] A ticket in `open/` with `blocked_by: ["?<slug>"]` or
      `["engine#?<slug>"]` still passes the lint and still shows
      `waits on <slug>, not yet a ticket` in `tickets graph` (the
      existing tests, unchanged).
- [x] `tickets/README.md`, `tickets/TEMPLATE.md`, the `ticket-lint`
      help, `work-ticket` step 5 and `write-ticket` step 6 no longer
      allow a placeholder on a `Follow-ups:` line.
- [x] `xtask/tests/skills.rs` fails, naming the file, the phrase and
      0135, when any of these is removed: rule 10's four phrases in
      `AGENTS.md`; the "main chat" line in `AGENTS.md` and in the
      conduct skill; `write-ticket`'s line for a conductor;
      `work-ticket`'s follow-up sentence; the chat-rule sentence in
      `AGENTS.md`, the conduct skill and `work-ticket` (one test over
      a text with a phrase removed, as 0114's).
- [x] `grep -rn -i "main chat"` over `crates/`, `studio/hooks/`,
      `docs/` and `xtask/src/` finds nothing: the word is in
      `AGENTS.md` and the conduct skill only.
- [x] The completion notes hold the table of the eight rules, each
      with its home, its guard by name, and the memory notes that are
      redundant once it is on `main`; rules 5, 6 and 7 name the ticket
      whose landing they wait on, if it isn't done.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The lint: a placeholder follow-up refused (each of the three forms),
  ids and `none` accepted, an id that is no ticket refused, a
  placeholder blocker still accepted.
- `xtask/tests/skills.rs`: the new required phrases, with `AGENTS.md`
  read, and a removed phrase named with its file and 0135.

## Completion notes

The `--base` pass of the ticket lint refuses a placeholder on a
`Follow-ups:` line and an id of this repository with no ticket, the docs
and skills say so, and `xtask/tests/skills.rs` reads `AGENTS.md` too and
keeps the twelve phrases of the standing rules (`STANDING`). Rules 3 and
7 were confirmed, and nothing of theirs changed.

The rules as they ended. "Phrases" is
`the_skills_keep_the_rules_tickets_rest_on` in `xtask/tests/skills.rs`;
`a_standing_rule_removed_is_named_with_its_file_and_0135` proves it on
each phrase of this ticket.

| # | The rule | Home | Guard | Redundant memory note, once the guard is on `main` |
|---|---|---|---|---|
| 1 | One CodeRabbit `review` per big PR, never `resume` | `AGENTS.md` rule 10; `work-ticket` step 7 | phrases | `coderabbit-free-plan.md`, and its line in `memory-index-1078a202.md` |
| 2 | Never usage-based pricing; a paid plan is flat per seat | `AGENTS.md` rule 10 | phrases | `no-usage-based-pricing.md` |
| 3 | An agreed landing order makes the second PR a draft | `work-ticket` step 3, the conduct skill (*Merge order*), the announce step | phrases (`AGREED_DRAFT`, `FORBIDDEN`); `the_step_keeps_a_landed_session_done_a_red_check_claimed_and_the_second_a_draft` in `announce/tests.rs` | `merge-order-enforced-by-draft.md` |
| 4 | "Main chat" is the conductor | `AGENTS.md`, *Who decides what*; the conduct skill, top | phrases | `main-chat-means-conductor.md` |
| 5 | A ticket asked for mid-course is written by a sub-agent | the conduct skill, *Off the thread* (0122, done); `write-ticket`, top | `the_conductor_never_writes_a_ticket_in_its_own_chat` in `crates/shuyi-crew/tests/conduct.rs`; phrases | `ticket-writing-off-the-main-chat.md` |
| 6 | The main chat stays lean, prose only; a failure resolves where it happens | the conduct skill, *Your own context stays small* (0122, done) | `the_skill_lists_the_jobs_off_its_thread_and_speaks_only_for_four_things` and `every_hand_back_is_a_few_prose_lines_with_a_file_for_the_detail` in `tests/conduct.rs`; `past_the_bound_course_step_and_sessions_print_counts_and_where_the_whole_is` in `tests/wake.rs` | `main-chat-lean.md` |
| 7 | Between overlapping items, the first finished lands first | the conduct skill, *The loop* step 2; `docs/shuyi-crew-ron.md`, *How `plan` reads them* (0125, done) | `a_speculative_item_is_told_what_it_was_scored_against_and_lands_when_it_passes` in `crates/shuyi-crew/tests/course.rs`; 0052's guard is still to come | `merge-policy-clean-over-order.md`, only once 0052 is done |
| 8 | A follow-up is a written ticket with its id | `tickets/README.md`, *Splitting*; the template; `work-ticket` step 5; `write-ticket` step 6 | `check_follow_ups` in the ticket lint, with `a_follow_up_not_yet_written_fails`; phrases | `follow-ups-are-tickets.md` |
| 9 | Fixes are a patch, features a minor, breaking changes a major (added here as 0164 asks) | 0164, open | 0164's, still to come | `release-versioning-rule.md`, only once 0164 is done |

The rule that a rule given in chat goes into the repository is in
`AGENTS.md` rule 2, the conduct skill and `work-ticket` step 3, kept by
the same phrases.

The brief named no memory notes for rules 4 to 8. Their names here come
from the list of notes the session was given, matched by each one's
one-line summary; no note was opened, so the conductor reads each before
it shows Nick the list.

Coordinated: told 0145 (`aa16c22debc84c2ca`), 0176
(`a95f4eb98874fa68e`), 0191 (`a5142c475dcbca22c`) and 0198
(`aacdfc7588af152bb`) before the first edit.

Follow-ups: 0052 (rule 7's second guard); 0164 (the versioning rule's
guard).
