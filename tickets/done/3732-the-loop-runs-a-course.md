---
id: "3732"
title: "The conductor's loop runs a course until nothing is ready: a goal unfolds into its tickets and their blockers, a ticket that needs the user asks and waits while the rest runs, and hands-off mode holds those and does the rest"
type: feature
milestone: "0.3.0"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3708", "engine#3758"]
nick_input: none
completed: 2026-12-17
---

# 3732 — The loop runs a course, on autopilot

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, 2026-12-02 (`docs/decisions.md`, *the studio's layers serve the
engine too, and sessions talk while they work*, its rules on the loop):
one continuous thread "just continuously hammering thru all unblocked
tickets, only stopping to prompt on explicit design decision questions
… or setup tickets"; a mode, his "braindead mode", in which the loop
leaves those tickets and does the ones that need no human; a course the
user sets ("priority 0 is now getting 3D support on the engine"),
unfolded "as a track into a DAG", top-level blockers first, run "up to
a hardware limited cap"; "as few mrg conflicts or manual human
touchpoints as possible once they set the course... like a ship with
autopilot", "without compromising on involving the human in real
design decisions".

3708 builds the conductor's loop (`status` → `plan` → workers →
reports → `land`) and records one run of it. This ticket makes the loop
run without the user: it doesn't end while anything is ready, it
follows a course, and it asks the user only what their level says to.
ADR-0187 §4 already makes a long thread safe (the chat holds nothing
that exists nowhere else); §5 says who is asked what.

**Either order with 3712:** if 3712 is done, a game's item reads
`human` from its open `AskBlocking` questions and the floor; if not, a
game's items read none, and 3712 sets it. Either way the floor holds:
`shuyi work` refuses what leaves the machine without a floor answer
(ADR-0187 §6), with no class needed.

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08): verification earns its cost as one completion check,
specific failures sent back, and bounded retries. A refused `done`
(3714), a failed `land` (3704) and a blocking validator finding each
lead to a retry, and nothing bounded them. An item whose failure is
environmental (a broken command in `shuyi-crew.ron`, a flaky replay)
would be retried for as long as the autopilot runs, burning slots, and
never reach the user's end report. The bound stops one item from
cycling; it doesn't stop the loop.
A second pass the same day, against the post's harness-audit doc,
corrected three things. The bound counted `rework` events, which
`store.rs` defines as a redo another item caused, "not a defect of its
own", and it counted a repeat on the same commit (a resumed `done`) as a
new attempt, so it would hold good items early (H4). The retry worker
couldn't see the bound it works under (H3, a cap the agent can't see).
And the `Stop` hook continued the conductor while items were ready even
when every slot was full, so it could only poll `status` until a worker
finished, spending the usage window (H3, fire-then-poll).
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b: the communication notes of
`claude-api/shared/model-migration.md`, "lead with the outcome";
`claude-api/shared/harness-audit.md` H2;
`claude-api/shared/managed-agents-onboarding-from-url.md` §6, an honest
hand-off), found that the end report's contents were listed but not its
form. Nick doesn't read code and wants no technical questions
(`AGENTS.md`), and a report of bare hold codes and refs (`hands-off`,
`R<n>`, `E<n>`, bare ids) is one he can't act on. It also counts 3708's
`errored` and `ended-unfinished` session ends with `capped` as not
attempts.

Today 85 open engine tickets need Nick (35 `decision`, 28 `setup`, 22
`sign-off`, counted 2026-12-02 with `grep -h '^nick_input:'
tickets/open/*.md`).

**Amended on 2026-12-15** after Nick's merge-order note (Nick,
2026-12-15: in the single-chat conductor flow, follow-ups "should join
the queue of work for the waves", and a human is in the pull request
loop only at the review level they chose). Two things changed. The
course is no longer fixed when `course <goal>` unfolds it: 0055 grows
it with the follow-up tickets its workers write, once each parent
lands, so this ticket's course is the input 0055 extends, and its end
report's form leaves room for 0055's block. And a `SignOff` now has a
second source, 0054's review level, so this ticket says how hands-off
and the review level relate (*Hands-off and the review level*, below).

**From 0054 (blocked by this ticket):** this ticket's `SignOff` comes
from `nick_input`, a game's question or floor class and the
`shuyi-crew.ron` rule; 0054 adds its review level as a second source,
building on this ticket's `SignOff` hold, patch identity and end
report. 0054 also makes `land`, under `land.to: PullRequest`, push a
`SignOff` item for its pull request and hold only the merge, the
user's merge on the host being the sign-off; this ticket's refusal
stands as written until then.

**Moved to `0.3.0` on 2026-12-16** (the agent's call, 0073): Nick's
priority after 0.2.0 is to conduct a track on the engine from a single
session, and the course is the part of that only this ticket builds.
Both its blockers are done, and it waits on no Studio ticket, so it
runs beside 0044 and 0045.

## Nick input

None. The working name `hands-off` for his "braindead mode" is recorded
in the decision; he may rename it, which changes only the words.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/model.rs`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew-plan/src/plan.rs`, `docs/schemas/item.v1.json`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/answers.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/hook.rs`, `studio/hooks/claude-code.json`, `.claude/skills/conduct/SKILL.md`, `.claude/skills/conduct/references/course.md`, `docs/course.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/course.rs`

**In:**
- **A course:** `shuyi work course <goal> [--fill] --ack R<n>`, live
  state (a journal event, ADR-0187 §1), so it takes a fresh charter read
  like every state-changing call (3705). A goal is a milestone (`3D`), a range or
  list of ids, a ticket's id, or a game's milestone. It unfolds into the
  goal's items plus every item they wait on through `blocked_by`,
  transitively, as one graph; `plan` takes the course's items before any
  other, ordered as ADR-0187 §2 orders them (rank, then critical-path
  length, so top-level blockers come first). `--fill` lets idle slots
  take ready items off the course; without it they stay idle. The
  answer lists the course: its items, waves, held items with their
  `why`, and the parked tickets in it.
- **From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §10
  item 1, §6 items 4 and 10): a goal may also be a phrase the user says
  ("let's work on 3D rendering today"). Picking its tickets is the
  conductor's judgment, not code's (Nick, 2026-12-15): it reads the open
  tickets, picks the ones that belong to the goal, and passes their ids.
  No resolver, matcher, lookup table or tag field does it, and Shuyi
  Crew parses no ticket file. The planner already runs what is
  unblocked and ranks by critical path, so the work that frees the most
  goes first, and the loop runs until the user is needed at their
  level. The conductor also writes a short, accurate title in the
  user's terms ("3D rendering") and names a few groups ("lighting",
  "shadows", "materials", "tests"), each with its share of the course's
  items. `course` records them in its event (`--title <words>`,
  `--group "<name>=<id>,<id>"`), so they survive a compaction, and the
  pane shows the title as today's goal. **Either order with 0045:** if
  0045 is done, `--group` takes its `groups` command's form, and
  `course` fills its snapshot's `goal` with this title, its landed
  window with the course and its first groups; if not, 0045 reads them
  and adds `groups`, which revises them and writes their lines. A part
  of the goal no open ticket covers, as the conductor judges it, goes
  to 3737's plan step; a goal whose tickets exist never sends the whole
  of it there. The `course` answer gives the whole course graph, not
  only its ready items: every item with its wave, or its hold and
  `why`, the later waves and the blocked items included. The `conduct`
  skill stops asking for a count: it triggers on a goal, says that the
  conductor picks the course's tickets and writes its title and groups,
  and its "run N tickets at once" and "up to the user's agent count"
  go. The course
  runs up to the cap, which is the machine's fit when no count is set
  (0003, 0007) and reads the harness's usage window once 0050 is done.
  **Either order with 0050:** if 0050 is done, the count words are
  gone from the skill: reword it for courses and keep its step 2's line
  that the cap reads the window; if not, drop the count words here, and
  0050 adds that line. The pane this ticket's *Out* leaves to 3721 is
  0046's.
- **A parked ticket in the course** is a question to the user (unparking
  is the user's, `AGENTS.md` rule 3); it is held with code `parked`
  until answered, and never started. Attended, it is asked; hands-off,
  it is held and listed, and asked when the mode returns to attended.
- **The loop doesn't end while anything is ready.** The conduct skill's
  loop goes on after each wave until `plan` has nothing to run and
  nothing runs. Where the harness has one, a `Stop` hook on the
  conductor's own chat (in Shuyi Studio's mod, never a project's
  tracked settings, ADR-0210) continues it with the next action only
  when `plan` admits an item into a free slot now, or the journal has an
  event the conduct skill's table acts on that the conductor hasn't
  handled (a conflict, a problem, an answer, a `landed`) (Claude Code
  `Stop`, Codex `Stop`, ADR-0187 §6). Otherwise it lets the turn end:
  ready items held by a full cap are not a reason to continue. A user's
  interrupt runs no `Stop` hook (Claude Code runs `Interrupt` instead),
  and `stop_hook_active` says only that a stop hook already continued
  the turn (Claude Code's hooks docs, checked 2026-12-13), so the hook
  doesn't end the turn on it alone: it records in Shuyi Crew's live
  state every reason it has continued for (each event, or item
  admitted) since it last ran without `stop_hook_active`, which clears
  the set, and with `stop_hook_active` set it continues again only for
  a reason not in the set. A reason the conductor doesn't act on then
  ends the turn instead of looping, and two such reasons can't take
  turns; Claude Code's cap of eight
  continuations in a row is a backstop, not the guard. The conductor
  is resumed by the harness's own worker-completion notification where
  3708's `harnesses.ron` says it has one; where it has none, the loop
  lives in the workflow script, and no text promises a notification. A
  harness with no `Stop` hook loops in its workflow script or skill
  only.
- **Items that need a human:** in `shuyi-crew-plan`, an `Item` gains
  `human: Option<Human>` (`Decision`, `Setup`, `SignOff`), read from an
  engine ticket's `nick_input` through the items command the engine's
  `shuyi-crew.ron` names (Shuyi Crew parses no engine file, its
  `AGENTS.md` rule 4) and from a game's open `AskBlocking` question or
  floor class (3712). A `Decision` or `Setup` is held before its work
  starts; a `SignOff` is worked like any item and held after, before
  it lands, since the user signs off on its result. `shuyi work land`
  (3704) itself refuses a `SignOff` item unless the journal holds the
  user's sign-off for its current patch (`docs/decisions.md`,
  2026-12-03). An item whose diff changes `shuyi-crew.ron`, landing on
  a local `main` (no pull request review), is a `SignOff` item too:
  0031 holds it with no answer that unlocks it, and this sign-off is
  that unlock. The patch's identity is the SHA-256 of `git diff --no-color --no-ext-diff -U0` from its
  merge base to its head (`--binary` too), with the line numbers
  dropped from each hunk header and each text file's `index` line
  dropped, since its blob ids change when `main` changes other lines
  of the file; a binary change keeps its full content in the hash.
  Each hunk is tagged with its place in the base file without a line
  number: how many earlier places in that file hold the same text
  as the hunk's removed lines (for a pure insertion, the line above
  it). Two patches making the same change at two places that read
  alike then differ, and lines added or removed elsewhere don't move
  the tag.
  With no context lines, a rebase that moves or changes
  only the lines around the change keeps the sign-off; whitespace
  counts, which `git patch-id` would ignore.
  A rebase that leaves the patch unchanged keeps the sign-off; any
  change to the patch makes it
  stale, so a resumed run or a direct call can't land an unseen result. Attended (the
  default): the loop asks each one as it becomes ready, in `ask-nick`'s shape for a decision (at most three
  at a time), the exact steps for a setup, the thing to look at for a
  sign-off; the item is held with code `human` while the rest of the
  graph runs, and the answer frees it. The loop waits on the user only
  when nothing else is ready.
- **Hands-off:** `shuyi work mode hands-off|attended` (live state, takes
  `--ack R<n>`, 3705). Hands-off holds every item with `human` set, with
  code `hands-off`, asks nothing, and never assumes the answer of a
  design decision or crosses the floor. Turning it off asks the held
  questions, three at a time. The loop's end report lists what waits on
  the user, largest unblocking first (the items each one would free).
  It differs from `one-shot` (3712): one-shot assumes and tells;
  hands-off holds.
- **Hands-off and the review level** (0054, blocked by this ticket)
  are two switches, not one; this ticket's hands-off holds a `SignOff`
  whatever its source, so it needs no change when 0054 lands. The
  review level decides *which* worked items need the user's look
  before they land (every pull request, the user-facing ones, or none)
  and makes those `SignOff`; the mode decides *when* the user is asked:
  attended asks each as it becomes ready, hands-off holds it with code
  `hands-off` and lists it in the end report, while every item the
  level doesn't hold lands when green. Hands-off never lowers the
  review level, and a review level never answers a `Decision` or a
  `Setup` or crosses the floor. A `SignOff` this ticket requires itself
  (a diff that changes `shuyi-crew.ron` landing on a local `main`) and
  3737's batch sign-off stand at every review level, `one-shot`
  included: neither is a pull request review.
- **The user's level still rules what is asked** (ADR-0187 §5): the loop
  never asks less than the level says, and an `engineer` level is asked
  every edge the planner adds or doubts. The engine keeps its fixed
  profile.
- **A per-item retry bound:** two fix attempts by default, set in
  `shuyi-crew.ron`. The attempts are counted from the journal: a
  failure is the item's refused `done`, failed `land` or blocking
  validator finding, and failures count per execution, the item's
  first run and each retry the conductor hands out, which writes a
  `retry { item, attempt, after }` event naming the failure it answers.
  However many failures one execution reports (a resumed `done` on the
  same commit, one result read twice), they count once; each execution
  that fails counts, whether or not its `head` moved, so a broken check
  that fails without the commit changing still reaches the bound. A
  `capped` call (3708), an `errored` or `ended-unfinished` session
  end (3708, each with its own bound there), a held push and a
  `land-queued` (0031's, each exit 3) are not attempts. `rework` events are never
  counted: the end report shows them beside the count. Past the
  bound, `plan` holds the item with a new typed code `failed` (in
  `shuyi-crew-plan`, pure data), naming the last failing event's ref.
  The rest of the graph keeps running. The end report lists `failed`
  items beside the ones held for the user, with what each blocks, and
  lists every open `problem` report (3708), not only those on failed
  items (**either order with 3708:** if 3708 is done, this ticket adds
  the list; if not, 3708 does). The retry briefs after a refused `done` (3714) and a failed `land` carry
  the failing run, and say once: "attempt n of N; past N the item is
  held with this failure and the rest of the course goes on".
  A `failed` hold is cleared only when the user asks, once its cause is
  fixed: `shuyi work clear-failed <item> --ack R<n>` (live state, 3705)
  writes `failed-cleared { item, after }`, naming the last failing
  event; attempts are counted from after it, the failure events stay,
  and the item is ready again. The end report's action for a `failed`
  item says to fix the cause and ask for this. The conduct skill runs
  it only on the user's word; it is a stop for a cycling item, not the
  floor, so nothing beyond that and the fresh read guards it.
- **The end report's form.** It starts with one outcome sentence
  (landed N of M; what is open and why). Then what the user must do,
  one plain sentence and one action each; then the assumptions,
  unverified items and defaults turned on, each with how to turn it
  off; then a pointer to `status` and the journal. No hold code or ref
  appears without a plain clause saying what it means.
- **A design page in Shuyi Crew's `docs/`** recording `human`, the
  codes `human`, `hands-off`, `parked` and `failed`, the course as an input of
  `plan`, and hands-off beside the levels, and how they depart from
  engine ADR-0187 §2 and §5. No engine ADR is edited.
- The `conduct` skill (Shuyi Crew's own): setting a course, the modes,
  the stop hook. The engine's pack skills are the engine's, and this
  ticket changes none.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 14): a `Setup` item is handed
  to the user as a checklist run in order, each step with what it
  produces and how to confirm it. The conductor never runs it.

**Out (do not do):**
- How many agents a worker uses (the `agents:` key, `engine#3733`), and
  the cap from the machine: 0003.
- Writing new tickets for a goal that lacks them: the course lists what
  it found; 3737's plan step writes them.
- A pane for the loop: 3721.
- Follow-up tickets a worker writes joining the running course, and
  their block in the end report: 0055.
- Which pull requests need the user's review, and merging the rest
  when green: 0054.
- A session of its own for a `Decision` or `Setup` item, which
  prepares its question against the code and the course before it is
  asked; the course's news and wakes for a waiting item; and the
  question as data for the studio's mod, posted without blocking the
  conductor's turn: 3751 (`docs/decisions.md`, 2026-12-03, *a ticket
  that waits on the user blocks only what needs its answer*).

**Estimated size:** about 1,300 lines (code 550, tests 450, skills and
docs 300).

## Implementation steps

1. `Human` and the course in `shuyi-crew-plan`'s types; `plan` takes
   them; golden cases.
2. `shuyi work course` and `mode`; their journal events.
3. `nick_input` read from the output of the engine's items command (if
   it lacks the field, that is filed as a request in the engine, its
   `AGENTS.md`, *Sibling repositories*); a game's loader reads its
   questions.
4. The loop and the stop hook in the skills; the end report.
5. The design page; docs.
6. A recorded run: a course on one engine milestone, attended then
   hands-off, in the completion notes.

## Acceptance criteria

- [x] `course` on a milestone whose tickets wait on tickets outside it
      lists those blockers first, and `plan` runs nothing off the course
      without `--fill`.
- [x] A parked ticket in a course is held with code `parked`: asked when
      attended; held and listed, not asked, when hands-off.
- [x] `course` without a fresh `--ack` is refused.
- [x] `course` on a list of ids with `--title` and `--group` records the
      title and the groups in its event, and `status` gives them back
      after the chat restarts; no code in the change matches words to
      tickets.
- [x] `land` refuses a `sign-off` item whose patch changed since its
      sign-off, and lands one rebased onto a newer `main` with its
      patch unchanged.
- [x] A `sign-off` ticket is worked, then held before landing with code
      `human`.
- [x] Attended: a `decision` ticket is asked once and held with code
      `human`, and the next wave runs the other ready items.
- [x] Hands-off: no question is asked; every `human` item is held with
      code `hands-off`; the end report lists them with what each frees.
- [x] The conductor's chat doesn't end its turn while `plan` admits an
      item into a free slot or an unhandled event waits (the stop hook's
      test, fed its input JSON).
- [x] With the cap full and two items ready, the stop hook lets the
      turn end; when a slot frees, the next `plan` starts an item; with
      `stop_hook_active` set, it continues for an unhandled event it
      hasn't continued for, and lets the turn end when every reason left
      is one it has continued for: with one unhandled event it continues
      once, and with two, A and B, it continues for A, then B, then
      ends rather than continuing for A again.
- [x] On a fixture journal, two `rework` events and one refused `done`
      count as one attempt, and two refused `done`s in one execution
      count as one; refused `done`s at one unchanged head in three
      executions (the first run and two `retry` events) hold the item
      with code `failed`.
- [x] A retry brief says which attempt it is, of how many, and what
      happens past the bound.
- [x] An item that fails three times with the default bound is held
      with code `failed`, naming its last failing event; the other
      ready items still run, and the end report lists it with what it
      blocks. After `clear-failed` on it, it is ready again with its
      three failure events still in the journal, and two more failures
      don't hold it while a third does.
- [x] The fixture end report's first line is the outcome sentence, and
      it contains no hold code or ref without a plain clause.
- [ ] ~~The recorded run's notes give the items landed, the questions
      asked, the conflicts and the wall-clock time.~~ (not done: moved
      to 0074)
- [x] The retry bound's default is validated by a before/after round
      of 3717 (or 0012's candidate arm) where one can run, with score
      and cost recorded; the completion notes say whether one ran.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `plan` with a course, `--fill`, `human` holds in both modes;
  the retry count from a fixture journal (`rework` not counted, one
  attempt per execution, an unchanged head counted again in a new
  execution) and the `failed` hold; the
  course's closure over `blocked_by` with a cycle refused; the end
  report's first line and its plain clauses.
- Integration: the stop hook; `course` and `mode` in a temporary
  repository of tickets.

## Completion notes

Done on branch `t3732-the-loop-runs-a-course`. The design page is
[`docs/course.md`](../../docs/course.md).

- **The planner** (`shuyi-crew-plan`, still pure and `no_std`): `Item`
  gains `human: Option<Human>` and `parked`; `Params` gains the
  `course` (its items and `fill`), the user's `attention`, the items
  past their bound (`failed`), the sign-off items `worked` and
  `signed_off`, and `not_ready`; `plan` takes the course first and holds
  with the new codes `human`, `hands-off`, `parked`, `failed` and
  `off-course`; `unfold` is the course's closure over `blocked_by`, in
  waves, a cycle refused. Eight golden cases.
- **The program:** `course` (with `--fill`, `--title`, `--group`,
  `--end` and `--report`), `mode`, `retry`, `clear-failed`, `sign-off`
  and `stop-hook`, each but `course --report` and `stop-hook` behind a
  fresh `--ack`; seven journal kinds (`course`, `course-ended`, `mode`,
  `sign-off`, `retry`, `failed-cleared`, `done-refused`); `retry.bound`
  in `shuyi-crew.ron`, 2 by default; `land` refuses a sign-off item
  without the user's sign-off at its patch now (`crates/shuyi-crew/src/patch.rs`
  is the patch's identity), and that sign-off unlocks an item changing
  `shuyi-crew.ron` on a local `main`; `status` gives back the course,
  its title and groups, and the mode.
- **The skill:** `conduct`'s step 1 sets the course from a goal (the
  conductor picks the tickets and writes the title and groups),
  `references/course.md` and `hands-off.md` are filled, the
  journal-event table gains the retry, `human` and sign-off rows, and
  `worker-brief.md` gains a retry's brief. 0050 had already taken the
  count words out; step 2's line that the cap reads the window is kept.

What a reader wouldn't expect:

- **A new `commands.graph`, not the `items` command's output.** `items`
  lists only ready items, one a line, and a course needs every open item
  with what it waits for. `graph` prints `shuyi-crew/graph/v1`
  ([`schemas/graph.v1.json`](../../docs/schemas/graph.v1.json)): each
  open item's `waits_for`, `human`, `parked`, `milestone` and title.
  The engine's commands answer none of it yet (its `tickets ready --all
  --json` has the waits but not `nick_input` or the milestone), so no
  course runs on the engine until it does: the recorded run is split
  off to 0074, which waits for that, and the request is the engine's
  ticket to write (its `AGENTS.md`, *Sibling repositories*).
- **A sixth code, `off-course`,** holds a ready item off a course that
  doesn't fill; the ticket named four.
- **The stop hook is a command, `shuyi-crew stop-hook`,** which the mod
  registers (0046) and 0044's `hook` takes in; `studio/` is still
  empty until those land. It learns which events the conductor handled
  from the `--after E<n>` it gives `watch --until-event`, which the
  store now keeps.
- **A refused `done` is the kind `done-refused`**, reserved here for
  3714's `done` to write; until 3714, a failed landing step is the
  only failure anything writes. 3714's ticket says so.
- **The retry bound's default was not validated by a round of 3717 or
  0012's candidate arm:** neither can run yet (3717 is open, 0012's arm
  isn't built). It stays 2 until one does.
- Tested on fixture projects only: `tests/course.rs` (the course, the
  holds in both modes, the retry bound, the sign-off hold, the stop
  hook fed its JSON), `tests/land.rs` (the sign-off at a patch, rebased
  or changed), and unit tests of the attempts, the patch's identity and
  the end report.

Follow-ups: 0074 (the recorded run on an engine milestone, once the
engine's commands answer `graph` v1); 0075 (this repository's own
`graph` command, so a course runs on Shuyi Crew's tickets); the
engine's ticket for its answer, offered as a session of its own.
