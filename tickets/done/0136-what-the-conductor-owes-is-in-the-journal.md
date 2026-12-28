---
id: "0136"
title: "What the conductor owes is in the journal: a promise it makes to the user is an `owed` line with what, to whom and when it is due, `status` and `step` print the open ones, a hook puts them in front of the conductor right after a compaction, and only a journal line closes one"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0136 — What the conductor owes is in the journal

## Context

On 2026-12-20, in the course "Finish 0.3.0", Nick asked the conductor
(his "main chat") to report, once its chat had compacted for the first
time, how its conducting changed. The conductor said it would and saved
the promise as a note in its own memory. The compaction ran. The
conductor's next turns went on with the course and reported nothing.
Nick: "looks like compaction ran and you didn't give me the report u
promised".

Nothing failed when the promise was dropped, because nothing of Shuyi
Crew knew of it. A memory note is read only when an agent thinks it
bears on the task, and a compaction is exactly when it thinks least.
Nick, the same day: "memory is fallible and not a deterministic thing",
and then: "ensure all these things are fixed with some deterministic
measures filed as tickets added to course to work after sev0".

The class: everything the conductor tells the user it will do later,
at a moment it does not control: after a compaction, after an item
lands, at the course's end, at the user's next message. Today each
lives in the chat, which a compaction cuts, or in memory. The journal
is what survives both (`docs/live-state.md`), and `status` and `step`
are what the conductor reads every wake turn, so that is where a
promise goes.

**What open tickets cover, and what they don't.**
- 0042 (done) built the compaction hooks (`PreCompact` writes the
  handoff; `SessionStart` on `compact` journals `compacted` and
  re-injects the handoff, `rehydrate.rs`). They re-inject the course's
  state. A promise isn't state today, so they re-inject none.
- 0122 (done) keeps the conductor's chat small and prose only. Its bound on what `step` and `status` print holds
  for the lines this ticket adds.
- 0135 moves Nick's standing rules out of memory into guarded text and
  checks. A promise is no rule: it is one thing owed once, and it is
  closed when kept.
- 0039 shows open questions in `status`: what the user owes an answer
  to. This is the other direction.

**Ready on landing:** it was written during the course and held, at
Nick's word of 2026-12-20, only until the three coordination fixes
(0124, 0125 and 0126, the last sev0) landed, which they have; it builds
on nothing of 0126.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/rehydrate.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/tests/live.rs`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/hooks/claude-code.json`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `xtask/tests/skills.rs`, `docs/live-state.md`, `docs/status.md`, `docs/studio-hooks.md`, `changelog/0136.md`

**In:**
- **An `owed` event.** `shuyi-crew journal owe --what <text> --to
  <whom> --due <when>` journals one line: what is owed (one sentence,
  at most 300 bytes), to whom (`user`, or an item's id for its
  worker), and when it is due, a closed set:
  - `after-compaction`: once this checkout's session has next
    compacted;
  - `after:<item>`: once that item has a `finish landed`;
  - `course-end`: when the course has nothing left to run;
  - `next-message`: at the user's next message.
  The line carries the branch it was written on, as every event does.
  A `--due` outside the set, an `after:` naming no item of the journal
  or the course, or an empty `--what` is refused, naming the set.
- **Closed only by a journal line.** `shuyi-crew journal owe --kept
  E<n>` (it was done) or `--dropped E<n> --why <text>` (the user said
  it is no longer wanted, in the `why`). An `owed` line with neither
  after it is open, whatever any chat, note or summary says. Closing a
  line that isn't an open `owed` is refused.
- **Due is computed, not remembered.** A line is *due* when its moment
  has come: a `compacted` mark for its checkout written after it (the
  hook below), the item's `finish landed`, the course's stop
  condition, or, for `next-message`, at once. It stays due until it is
  closed.
- **`status` prints the open ones**, in its prose form and its JSON
  (`status.v1.json`): each with its id, what, to whom and its due
  moment, the due ones first and marked. Whether they are in the part
  `--ack` hashes is the worker's choice, given in the completion
  notes.
- **`step` prints the due ones.** Its answer (`step.v1.json`) gains an
  `owed` field: the lines that are due and open, each one line. A step
  whose only news is a line that became due is an answer with
  something for the conductor, so the watcher's wake rule (0102, 0121)
  counts it. When nothing is left to run, the answer lists every open
  line, due or not, and the end report (`endreport.rs`) has them under
  a heading of their own: a course doesn't end with a promise unsaid.
- **A hook puts them in front of the conductor after a compaction.**
  `shuyi-crew hook claude-code SessionStart` exists (0042), registered
  in `studio/hooks/claude-code.json` for the `compact` source, and
  journals `compacted` already. Here:
  1. that `compacted` mark, for the checkout the input's `cwd` is in,
     makes the `after-compaction` lines written there due;
  2. after 0042's re-inject, the same answer carries the open `owed`
     lines of that checkout's branch as additional context, the due ones
     first, at most 2 KB, with the one command that closes each. With no
     open line it adds nothing.
  It fails open (`AGENTS.md` rule 6): no `shuyi-crew.ron` above the
  `cwd`, no store, or any error, and it prints nothing and exits 0.
  A worker's session sees only the lines of its own branch, so a
  worker's compaction shows it none of the conductor's.
- **The other harnesses.** `status` and `step` print the lines on
  every harness. The injection is Claude Code's here; Codex gets the
  same through its own `SessionStart` (`studio/hooks/codex.json`, 0048),
  and `harnesses.ron` gains a row, `OwedAfterCompaction`,
  `Known` for what was checked on the day, `No` or `ToVerify` with
  "`step` prints them at the next wake turn" for a harness whose
  compaction hook injects nothing (Grok Build), `bare-mcp` `No`.
- **The conduct skill.** When the conductor tells the user it will do
  something later, it runs `journal owe` in the same turn, and it
  never saves a promise only to memory or leaves it only in the chat;
  when it keeps one, `journal owe --kept`. `journal-events.md` gains
  the two rows. `xtask/tests/skills.rs` requires the sentences
  (its `PHRASES` table, as 0114).
- `docs/live-state.md` (the events), `docs/status.md`, and
  `docs/studio-hooks.md` (the hook) say the same.

**Out (do not do):**
- 0042's handoff block and its re-inject of state: they stay as they
  are.
- Reading, writing or checking an agent's memory store (0135's Out
  says why no hook can).
- Detecting a promise from the chat's text: the conductor writes the
  line; the guard is that everything downstream reads only the line.
- A hook that blocks the end of a turn while a line is due: it would
  hold a session on a promise the user has just withdrawn in chat.
- What the user owes (open questions): 0039, 3751.

## Implementation steps

A suggested plan; say where order matters and why.

1. The events (`owed` and its two closers) in `store.rs` and
   the schema; `journal owe` in `live.rs`; open and due as one pure
   function over the events, with its tests. First: everything else
   reads it.
2. `status` and `step`'s `owed`, the end report's heading.
3. The owed lines in 0042's `SessionStart` answer (`rehydrate.rs`).
4. The skill, `journal-events.md`, the docs, the `harnesses.ron` row.

## Acceptance criteria

- [x] `journal owe --what … --to user --due after-compaction` writes
      one `owed` event; a `--due` outside the set, an `after:` naming
      no known item, and an empty `--what` are each refused, naming
      the set (a test each).
- [x] The incident, as a test with a temp repository: an `owed` line
      due `after-compaction`; `step` doesn't list it; `shuyi-crew hook
      claude-code SessionStart` with a `compact` input whose `cwd` is
      that checkout prints the line and its closing command, and
      journals `compacted`; the next `step` lists it as due, and so
      does every later `step` and `status`, until `journal owe --kept
      E<n>`; after that none does.
- [x] An `after:<item>` line is due in the first `step` after that
      item's `finish landed`, and not before (a test).
- [x] A `course-end` line is in the step's answer when nothing is left
      to run, and in the end report under its own heading; a course
      with an open line never prints an end report without it (a
      test).
- [x] `--kept` and `--dropped --why` each close a line; `--dropped`
      without `--why`, and closing an id that is no open `owed`, are
      refused (tests).
- [x] The hook, with a `compact` input: in a folder with no
      `shuyi-crew.ron` above it, and with a store it cannot read, it
      prints nothing and exits 0; with no open line it adds nothing;
      in a worker's worktree it prints only that branch's lines; with
      40 open lines its answer is at most 2 KB and says how many more
      `status` shows (a test each).
- [x] `studio/hooks/claude-code.json` still registers `SessionStart`
      for `compact` through `hooks/rail.sh`, and a test reads the file and
      fails when the entry is gone.
- [x] The conduct skill and `journal-events.md` say a promise is a
      `journal owe` line in the same turn and never only a memory
      note, and `xtask/tests/skills.rs` fails, naming the file, the
      phrase and 0136, when either sentence is removed.
- [x] `harnesses.ron` has `OwedAfterCompaction` for each harness, each
      cell `Known` with its date and source, or `No` / `ToVerify` with
      what stands in.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/live.rs`: `journal owe`, its refusals, its
  two closers; open and due for each `--due`.
- `crates/shuyi-crew/tests/status.rs`: the open lines in both forms,
  due first.
- `crates/shuyi-crew/tests/hook.rs`: the `SessionStart` cases above,
  the fail-open ones included, and the entry in `claude-code.json`.
- `crates/shuyi-crew/tests/conduct.rs`: the incident end to end, and
  the course's end with an open line.
- `xtask/tests/skills.rs`: the skill's two sentences.

**Estimated size:** about 450 lines, half of them tests.

## Completion notes

`journal owe` writes a promise as an `owed` line, and `owed-kept` or
`owed-dropped` closes it. Open and due are computed from the journal by one
module, `owed.rs`, which `status`, `step`, the compaction hook, the watcher
and the end report all read.

What a reader wouldn't expect:
- The watcher wakes on a `compacted` only when it made an open line of the
  conductor's due, and once: no reminder wakes a chat with nothing to say.
  The hook on a turn's end leaves that event out, so it never holds a turn.
- `status`'s open lines are in the part its digest covers, so `status
  --since` says when one comes due. `docs/status.md` gives when they are
  cut.
- The compaction of a worker that is a sub-agent, hooking from its
  conductor's checkout, is now journaled for the worker's branch, known by
  the input's `agent_id`. Before, it was journaled for the conductor's, and
  would have made the conductor's lines due and shown them to the worker.
  A sub-agent whose run is unknown journals none, and is shown nothing owed.
- `course-end` is due when the plan admits nothing and no run is open: a run
  that waits for its pull request's merge still is one. A course ended, or
  replaced by another, is over too, and the line stays due from then on.
- With a store it can't read, the hook exits 0 and says nothing of what is
  owed. It still says once a session that Shuyi Crew's checks are off, as
  every hook did before this ticket; the criterion's "prints nothing" was
  written without that line, which stays.
- The end-to-end tests are in `tests/course.rs`, not `tests/conduct.rs`:
  the first has the `step` fixtures, the second reads the skill's text.
- Codex and Grok Build get the lines through the code they share with Claude
  Code's hook, with nothing written for them; neither was run, so their
  `OwedAfterCompaction` cells are `ToVerify`.

Not seen yet: the hook's text in a real chat of the desktop app after a real
compaction. The tests feed the hook its input.

Follow-ups: none
