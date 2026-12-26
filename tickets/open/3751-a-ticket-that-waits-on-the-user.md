---
id: "3751"
title: "A ticket that waits on the user gets a session of its own that prepares its question, hears the course while it waits, and holds only what needs its answer; its question is data the studio's mod shows"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3730", "3732", "engine#3758"]
nick_input: none
completed:
---

# 3751 — A ticket that waits on the user

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, 2026-12-03 (`docs/decisions.md`, *a ticket that waits on the user
blocks only what needs its answer*): he sets a course ("do feature
ABCD") and goes to sleep. Of its eight tickets, 1 and 3 have no
blocker and 2 needs his direction; 4 waits on 1 and 3, 5 on 2 and 4, 6
on 5, 7 on 4 and 8 on 7. He wants 1, 2 and 3 to start at once, each in
its own session; 2 to wait on him while 4, 7 and 8 run and land; 5 and 6
to wait for 2; and 2 to hear what the other sessions did while it
waits.

What the open tickets already give, and what they lack:

- The planner (ADR-0187 §2, 3701) holds an item only while a hard edge
  is unmet or a blocking question holds it, and sorts the ready ones by
  rank and critical-path length. In Nick's graph it already runs 4, 7
  and 8 while 2 waits, and holds 5 and 6.
- 3732 reads `nick_input` as `Item::human`. Attended, it asks a ready
  `Decision` or `Setup` item at once and holds it with code `human`
  while the rest runs, so in Nick's graph 2 is asked in the first
  cohort beside 1 and 3. What 3732 doesn't give it is a session of its
  own: the conductor asks the ticket's question as written, with no
  worker reading the code and the course first to check its options
  and their costs, and no one holds the question afterwards to keep it
  current.
- 3730 addresses a run's messages by the resources it shares, so ticket
  1's landing reaches ticket 2 only if their footprints meet. Nothing
  tells a waiting item what landed on its course, and a question asked
  at midnight is stale by morning: its options' costs, and even which
  options exist, can change when 4 lands.
- Where a question shows, how it is held and how the user answers it
  are surfaces, and the studio's surfaces are a mod of the harness
  (Nick, 2026-11-28, *the north star*; 3721): in Claude's desktop app a
  mod can add an inbox of waiting questions beside the chat, with
  buttons that answer them, holding a question without holding any
  session's turn. So this ticket builds the question as data, and the
  mod shows it; 3721 designs that surface. The base harness, with no
  mod, is the fallback, and there a question asked with a blocking tool
  (`AskUserQuestion` in Claude Code) holds the turn that asked it until
  the user answers (checked 2026-12-03); asked in the conductor's chat,
  it would stop the whole loop.

**Either order with 3721:** if 3721 is done, add the waiting questions
(from `shuyi work questions --json`, below) to the question inbox of
its Claude Code build ticket, or, if that ticket is done too, show them
in the inbox it built; if not, nothing to do (3721 plans the inbox on
`questions`).

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §4;
`docs/studio-plugins.md`): the clause above takes its first branch. Its
Claude Code build ticket is 0046, and the question inbox is that
pane's needs-you card. **Either order with 0045:** if 0045 is done,
count the posted waiting items in its pane snapshot's `questions` and
make their runs `needs-you`; if not, nothing to do (0045 counts them).
**Either order with 0047:** if 0047 is done, add each option's clips,
read from the record it keeps, to `questions --json`; if not, nothing
to do (0047 adds them). **Clips in the needs-you card (0046, 0047,
3751):** the card is in 0046's pane, showing this ticket's questions;
the clips are 0047's. Whichever of 0047 and 3751 lands second wires
0047's clips (both options in one animated `Svg`, in step, and "Full
size" opening 0047's local player in the desktop app's built-in
browser) into the card: if 0047 lands after the card exists, 0047 wires
them; if 3751 adds the card after 0047 landed, 3751 wires them in. If
0046 lands after both, it draws the card with them. **Either order with 0048:**
the forms offer only the items `questions --json` marks `posted:
true`, never one held by the limit of three or by hands-off. If 0048
is done, its MCP server offers the waiting questions as elicitation
forms: add them, posted ones only; if not, nothing to do (0048 builds
the forms on `questions --json`, posted ones only).

**Either order with 3712:** if 3712 is done, extend its `shuyi work
answer` to take `--item <id>` and `--revision <n>` for an engine
ticket's waiting question, writing the `answered` event below; if not,
add `shuyi work answer <item> --revision <n> --text <text>|--option <n>
--ack R<n>` for a waiting item, and
3712 extends it to a game's question files.

**From 0089 (done):** the journal has an `answered { item, start }`
kind already, written by `shuyi-crew journal answered <item>` when a
worker that asked the user in its own session (`journal ask`) has the
answer; the pane reads an open `ask` as needs-you. This ticket's
`answered` event extends that kind (its `revision` and `answer` fields,
optional, so 0089's events still read) rather than adding a second kind
of that name. 0097 built an answer box in the pane and dropped it (Nick, 2026-12-25):
a press on a needs-you worker opens its chat, whose card has a button for
each answer. The needs-you card here must not bring that box back.

**Either order with 3736:** if 3736 is done, an item held `unready` by
an asked `Product` node is a waiting item here too, and the `answered`
event is its event, gaining `item` and `revision`; if not, add the
`answered` event as below, and 3736 extends it to its question nodes.

**Either order with 3731:** if 3731 is done, a wake (below) is its
push, the one-line pointer through the harness's messaging; if not,
the `conduct` skill sends that pointer itself, and 3731 moves it into
its push.

**Either order with 3752:** if 3752 is done, the course's landing
line is its `landed` event (written for a PR merged on GitHub too, not
only by 3704's `land`); if not, nothing to do (3752 makes this ticket
read `landed`).

**Either order with 0028:** whichever lands second makes the free text
this ticket writes (`wait --revise --why`, `wait --reopen --why` and
`answer --text`) pass 0028's credential check before any event is
written; a refused call writes no event and changes no revision.

**On the move from the engine (3758):** the step that prepares a
`decision` or `setup` ticket's question before it is asked is the
engine's own skill text, carved into `engine#3769` (its `work-ticket`
skill, which stays the protocol without Shuyi Crew). This ticket hands
a human item's preparation to its worker, who follows its project's
step; it edits no engine skill, and adds nothing to the engine's MCP.

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08), against its harness-audit doc: an answer can come
from several surfaces, and a resumed conductor may run `answer` again,
so two `answered` events for one item, perhaps with different answers,
would leave the worker not knowing which to follow (H4, a step that
isn't safe to repeat). A second `answer` for one revision now writes
nothing.

## Nick input

None. Nick set the behaviour on 2026-12-03; how it is built is
technical.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/src/questions.rs`, `crates/shuyi-crew/src/address.rs`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/harnesses.ron`, `studio/skills/conduct/SKILL.md`, `docs/waiting.md`, `docs/course.md`, `crates/shuyi-crew/tests/questions.rs`

**In:**
- **Two phases of a human item**, in `shuyi-work` (pure, golden
  tables). A `Decision` or `Setup` item (3732's `Human`) whose hard
  edges are met, that has no `waiting` event with `prepared: true`
  (below) and no answer is *ready to prepare*, and `plan` runs it like
  any ready item, under the cap and in ADR-0187 §2's order (rank
  first); among ready items of one rank it goes first. Being prepared
  is that event, not being posted, so a prepared question that
  hands-off keeps unposted is never prepared again.
- **Asked at once, prepared after.** Preparing takes a slot and time,
  and 3732's asking takes neither, so preparation never delays the
  ask: when a human item becomes ready, the conductor posts the
  ticket's question as written, as 3732 asks it, as revision 1 with
  `prepared: false`, whether or not `plan` also gives its preparation a
  slot in that wave. The prepared question from its session, when it
  comes, is the next revision of that question, never a new one.
- **Three posted at a time** (3732's limit). A question as written
  beyond the third posted is recorded with `posted: false` and the
  reason `limit`, and is posted, in `plan`'s order, when a posted one
  is answered. A prepared revision of an unposted question stays
  unposted with it; one of a posted question replaces it in place, so
  a revision never adds to the count.
- **An answer ends the preparation.** An `answered` event is final for
  its item unless its worker reopens it (*an answer to an older
  revision*, below): the item is ready to work, and nothing else holds
  it with `human` again. A preparation that is still running when it
  comes is not stopped: its session reads the answer at its next step
  (the `inbox` piggyback, 3730) and goes on as the item's worker, from
  the answer. A `waiting` event for an answered item is refused by `wait`,
  naming the `answered` event, so a late post never holds it again or
  keeps its dependents blocked. An answer before the preparation
  starts skips it.
- **Held while it waits.** Once its question is posted, the item is
  held with 3732's code `human` and takes no slot, beyond the slot its
  preparation takes while it runs. Once answered, it is ready again,
  and runs to landing like any item. A `SignOff` item
  keeps 3732's order (worked, then held before landing); while held it
  is a waiting item for everything below.
- **Only what needs the answer waits.** An item whose hard edges reach
  a waiting item is held with `blocked by <id> (waits for the user)`;
  every other item is planned as if the waiting one weren't there. The
  answer is never assumed: the edge stays hard, and no item that needs
  it runs speculatively on the recommendation (ADR-0187 §5's
  provisional decisions are a game's `AskBatched` questions, not this).
  Nick's graph is a golden case: wave by wave, 1, 2 and 3 start; 2
  waits; 4, then 7, then 8 run; 5 and 6 stay held until the answer.
- **The preparation**, by the item's worker, following its project's
  own step (in the engine, the `work-ticket` skill's step of
  `engine#3769`); the `conduct` skill hands the item to it: a `decision`
  ticket's worker does what `ask-nick` does before it asks (reads,
  finds the options, their costs, a recommendation, "or describe your
  own", at most three questions); a `setup` ticket's worker writes the
  checklist 3732 hands the user. It does nothing that depends on the
  answer. It writes its `## Progress` (3573), then posts.
- **Hands-off** (3732): a human item is still prepared, but only in a
  slot no other ready item wants. Its `waiting` event is written with
  `posted: false`, and the item is held with 3732's code `hands-off`,
  taking no slot, so the loop can end and report it. Turning the mode
  back to attended posts each such question (a `posted` event), which
  is when 3732 asks it.
- **The question is data; its surfaces are adapters.** `shuyi work wait
  <item> --question <file> [--as-written] --ack R<n>` writes a `waiting
  { item, question: ref, revision, posted, prepared }` journal event:
  `posted` false with its reason when the mode is hands-off or three
  are already posted (above), `prepared` false with `--as-written`
  (the conductor's post) and true from the item's own session, whose
  post is the next revision of the question as written. `shuyi work questions [--json]` lists every waiting
  item: its
  question's latest revision, each revision's why, the items its answer
  frees with the critical path's share first ("frees 5, 6; 2 of the
  course's 3 remaining steps"), and whether it is posted or held by
  hands-off. Every surface reads that answer and holds no question of
  its own (ADR-0187 §6):
  - the studio's mod in Claude's desktop app, the inbox 3721 designs,
    where the user answers with its buttons;
  - the top of `status` (3705), unposted ones marked;
  - without the mod, the waiting session's own pane, as the closing
    message of its turn, never a blocking tool, so the session can be
    woken (below);
  - the harness's notification where it has one (checked on the day;
    `harnesses.ron`, 3708, gains the row).
  An unposted question reaches only `questions` and `status` until its
  `posted` event. The conductor never asks a waiting item's question
  with a blocking tool while anything runs or is ready. An answer
  given anywhere (the mod's inbox, the waiting session, the conductor's
  chat, `shuyi work answer`) is one `answered { item, revision, answer:
  ref }` event, its `revision` the one the user was shown: every
  surface submits it, and `answer` refuses a call without `--revision`,
  so a delayed retry is never read as an answer to a later revision.
  The conductor's next step reads it and plans what it
  frees. `answer` on an item that already has an `answered` event for
  that revision writes nothing: with the same answer it prints the
  existing event and exits 0; with a different one it is refused,
  naming the existing event and that only a reopen (below) asks again.
  After a reopen, `answer` takes one answer for the reopened revision,
  under the same rule; one naming a revision older than the reopened
  one writes nothing, refused naming the reopen unless it repeats that
  revision's recorded answer.
- **The waiting session is idle, not gone.** Where the harness keeps a
  session open between turns (Claude Code's local sessions), it stays
  open and idle, holding no slot of `cap` or `sessions` (3733); where
  it doesn't, a fresh worker resumes it from its progress note (3708).
- **The course's news reaches it.** 3730's addressing gains the course
  (3732): the landing event of an item on the course (3704) reaches every
  live run on it, as one line each (the item, its title, its PR, the
  resources it changed), and so does a `choice` or `agree` on a resource
  the waiting item's footprint names. Reading costs no turn: the lines
  wait in its inbox.
- **A wake brings its question up to date.** A waiting session is woken
  for one turn when an unread line touches its question: a landing of
  an item on its own edge path (a blocker or a dependent), one that
  shares a resource or a lift word with it (3567), or a `choice` on a
  resource its question names. The turn re-reads the question against
  what landed and either leaves it (an `ack` with a one-line why) or
  revises it: `shuyi work wait <item> --revise --question <file> --why
  <text>` writes a `revised { item, revision, why }` event, keeping the
  question's id. It changes no code and no other item. When nothing is
  ready and nothing runs, each waiting item with unread lines gets one
  such turn, so every question the user wakes to reflects all that
  landed. A wake takes a slot like any worker, after every ready item,
  so the cap holds.
- **An answer to an older revision is kept.** The resumed worker reads
  the revisions' whys and its inbox first, and asks again only when
  the option chosen no longer exists or changed in substance, saying
  which revision changed it. Asking again is a reopen: `shuyi work wait
  <item> --reopen <answered event> --question <file> --why <text>`
  writes `revised { item, revision, why, reopens }`, a new revision of
  the same question. It is accepted only when the answer is to a
  revision older than the latest and the why names the newer one; an
  answer to the latest revision can't be reopened, and any other `wait`
  on an answered item stays refused. The reopened question is posted
  or not as a new one is: attended, the item is held with `human`
  again and its question posted under the limit of three; hands-off,
  it is recorded `posted: false` and held with `hands-off` until the
  mode turns attended. Either way its dependents wait again until the
  reopened revision's answer.
- **A design page in Shuyi Crew's `docs/`** recording how this departs
  from engine ADR-0187 §2 (the two phases, their order, the `waits for
  the user` reason, the course's addressing) and §5 (posting instead of
  asking in the conductor's turn; the wake), and amending 3732's page
  where it says a human item is held before its work starts.
- The `conduct` skill (3708's, Shuyi Crew's own): the first wave,
  posting, the wake, reading an answer, and handing a human item's
  preparation to its worker.
- A recorded run on the engine, in the completion notes: a course of at
  least six tickets, one a `decision` answered after at least four of
  the others landed; the items landed while it waited, its revisions
  and their whys, and the wall-clock time from its posting to its
  answer.

**Out (do not do):**
- The course, `Human`, hands-off mode and the sign-off's patch identity:
  3732.
- Messages between runs that share resources, and their guard: 3730.
- Delivering a run's messages through hooks: 3731.
- A game's routing by level and provisional decisions: 3712.
- The question pass and an item's question tree: `engine#3735`, 3736.
- The engine's `work-ticket` step that prepares the question:
  `engine#3769`.
- The mod's inbox itself, its look and its buttons: 3721 designs it and
  writes its build ticket.

**Estimated size:** about 1,200 lines (code 500, tests 450, skills, the
ADR and docs 250).

## Implementation steps

1. In `crates/work`: the prepare and waiting phases of a `Human` item,
   their order among ready items and the `waits for the user` reason;
   golden cases, Nick's graph among them.
2. In `crates/cli/src/work/`: `wait` (with `--revise` and `--reopen`),
   the `waiting`, `posted`, `revised` and `answered` events (3703's
   schema, a new minor version), and `answer` as the clauses above say.
3. 3730's addressing: the course's landings, and `choice`/`agree` on a
   waiting item's footprint; the wake rule, pure, with unit tests.
4. `questions` and its `--json`; `status`'s waiting block, with what
   each answer frees.
5. The `conduct` skill, `harnesses.ron`'s notification row, the design
   page.
6. The recorded run.

## Acceptance criteria

- [ ] On Nick's graph, `plan` runs 1, 2 and 3 in the first wave with a
      cap of 3; after 2 posts and 1 and 3 land, it runs 4, then 7,
      then 8, and holds 5 and 6 with `waits for the user` until 2's
      `answered` event.
- [ ] A second `answer` for an answered revision writes no event: the
      same answer prints the existing event, and a different one is
      refused, naming it and the reopen.
- [ ] A `decision` item ready to prepare runs before a non-human item
      of the same rank.
- [ ] With a cap of 1 and a ready item of a lower rank number, a ready
      `decision` item's question is posted as written in that wave, with
      `prepared: false`; its session's question later is revision 2; an
      answer before that skips the preparation.
- [ ] With three questions posted, a fourth ready `decision` item's
      question is recorded unposted with reason `limit`, and posted when
      one of the three is answered; a prepared revision of a posted
      question leaves the count at three.
- [ ] An answer while the item's preparation runs: the preparation's
      later `wait` is refused naming the answer, the item is never held
      with `human` again, and its dependents become ready.
- [ ] Hands-off: a prepared, unposted item is held with `hands-off` and
      never prepared again, and the loop ends with it listed; neither
      its session's pane nor a notification shows its question; turning
      attended posts it without preparing it again.
- [ ] A posted item takes no slot: with a cap of 2 and one item
      waiting, two other items run.
- [ ] No item whose hard edges reach a waiting item runs, speculative
      or not, before its answer.
- [ ] A landing on the course reaches a waiting item's inbox when the
      two share no resource; a run off the course gets nothing.
- [ ] A landing on a waiting item's edge path wakes it; a landing
      sharing nothing with its question doesn't.
- [ ] `wait --revise` keeps the question's id and adds a revision with
      its why; `status` shows the latest revision.
- [ ] With nothing ready and nothing running, each waiting item with
      unread lines gets exactly one refresh turn.
- [ ] An answer to revision 1 after a revision 2 that removed its
      option is asked again, naming revision 2: `wait --reopen` writes
      revision 3 and holds the item with `human`; an answer to revision
      3 is recorded once, and a repeat of it writes nothing; `--reopen`
      of an answer to the latest revision is refused. The same reopen
      in hands-off mode records revision 3 unposted and holds the item
      with `hands-off`, not `human`.
- [ ] After that reopen, a delayed `answer --revision 1` with a
      different answer is refused naming the reopen, one with the same
      answer prints revision 1's event, and neither writes an event or
      frees the item, which stays held for revision 3; `answer` without
      `--revision` is refused.
- [ ] Once 0028 is done, a fixture token of each of its shapes in
      `wait --revise --why`, `wait --reopen --why` or `answer --text` is
      refused, and the journal, the question's latest revision and the
      item's hold are unchanged.
- [ ] `questions --json` is byte-identical for one journal read twice,
      and lists a hands-off item as unposted.
- [ ] In the recorded run the conductor's chat used no blocking
      question tool while anything was ready or running.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the two phases and their order in `plan`; the wake rule; the
  course's addressing; the four events' schema.
- Snapshot / integration: Nick's graph as a golden plan, wave by wave;
  `wait`, `wait --revise`, `wait --reopen` and `answer` in a temporary
  repository of tickets.

## Completion notes
