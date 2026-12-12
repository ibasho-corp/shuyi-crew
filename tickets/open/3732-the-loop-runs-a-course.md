---
id: "3732"
title: "The conductor's loop runs a course until nothing is ready: a goal unfolds into its tickets and their blockers, a ticket that needs the user asks and waits while the rest runs, and hands-off mode holds those and does the rest"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3708", "engine#3758"]
nick_input: none
completed:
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

Today 85 open engine tickets need Nick (35 `decision`, 28 `setup`, 22
`sign-off`, counted 2026-12-02 with `grep -h '^nick_input:'
tickets/open/*.md`).

## Nick input

None. The working name `hands-off` for his "braindead mode" is recorded
in the decision; he may rename it, which changes only the words.

## Scope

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
- **A parked ticket in the course** is a question to the user (unparking
  is the user's, `AGENTS.md` rule 3); it is held with code `parked`
  until answered, and never started. Attended, it is asked; hands-off,
  it is held and listed, and asked when the mode returns to attended.
- **The loop doesn't end while anything is ready.** The conduct skill's
  loop goes on after each wave until `plan` has nothing to run and
  nothing runs. Where the harness has one, a `Stop` hook on the
  conductor's own chat (in Shuyi Studio's mod, never a project's
  tracked settings, ADR-0210) continues it with the next action while
  `status` shows ready items (Claude Code `Stop`, Codex `Stop`,
  ADR-0187 §6); a harness with none loops in its workflow script or
  skill only.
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
  2026-12-03). The patch's identity is the SHA-256 of `git diff --no-color --no-ext-diff -U0` from its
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
- **The user's level still rules what is asked** (ADR-0187 §5): the loop
  never asks less than the level says, and an `engineer` level is asked
  every edge the planner adds or doubts. The engine keeps its fixed
  profile.
- **A design page in Shuyi Crew's `docs/`** recording `human`, the
  codes `human`, `hands-off` and `parked`, the course as an input of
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
- A session of its own for a `Decision` or `Setup` item, which
  prepares its question against the code and the course before it is
  asked; the course's news and wakes for a waiting item; and the
  question as data for the studio's mod, posted without blocking the
  conductor's turn: 3751 (`docs/decisions.md`, 2026-12-03, *a ticket
  that waits on the user blocks only what needs its answer*).

**Estimated size:** about 1,300 lines (code 550, tests 450, skills and
docs 300).

**Split:** past 1,000 lines, split off hands-off mode and its end report
into a new ticket.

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

- [ ] `course` on a milestone whose tickets wait on tickets outside it
      lists those blockers first, and `plan` runs nothing off the course
      without `--fill`.
- [ ] A parked ticket in a course is held with code `parked`: asked when
      attended; held and listed, not asked, when hands-off.
- [ ] `course` without a fresh `--ack` is refused.
- [ ] `land` refuses a `sign-off` item whose patch changed since its
      sign-off, and lands one rebased onto a newer `main` with its
      patch unchanged.
- [ ] A `sign-off` ticket is worked, then held before landing with code
      `human`.
- [ ] Attended: a `decision` ticket is asked once and held with code
      `human`, and the next wave runs the other ready items.
- [ ] Hands-off: no question is asked; every `human` item is held with
      code `hands-off`; the end report lists them with what each frees.
- [ ] The conductor's chat doesn't end its turn while `plan` has items
      to run (the stop hook's test, fed its input JSON).
- [ ] The recorded run's notes give the items landed, the questions
      asked, the conflicts and the wall-clock time.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `plan` with a course, `--fill`, `human` holds in both modes; the
  course's closure over `blocked_by` with a cycle refused.
- Integration: the stop hook; `course` and `mode` in a temporary
  repository of tickets.

## Completion notes
