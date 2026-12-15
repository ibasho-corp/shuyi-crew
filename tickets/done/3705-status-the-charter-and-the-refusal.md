---
id: "3705"
title: "shuyi-crew status rebuilds a chat's working memory in one budgeted answer, and a state-changing call without a fresh charter read is refused"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3703", "engine#3516", "engine#3917", "engine#3758"]
nick_input: none
completed: 2026-12-14
---

# 3705 — Status, the charter and the refusal

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's answers of 2026-11-28 (`docs/decisions.md`, *the north star*),
as amended on 2026-12-02 (*the studio's layers serve the engine too,
and sessions talk while they work*), shape this ticket, and where its
text below says otherwise they win:

- **The studio is for games first, and its layers serve the engine
  too** (amended 2026-12-02). It is for every game made with Shuyi, and
  Nick tries it first on Visions of Shuyi's work; where a game's need and
  the engine's pull apart, the game's wins. The decision lists which
  layers serve the engine's own tickets.
- **Harnesses first, at tier 2.** It rides on the agent tools people
  already use (Claude Code, Codex, Cursor), through skills, MCP, and
  plugins and mods that change the harness's own UI and behaviour
  (3721). A Shuyi app of our own, Shuyi Studio (a working name), is the
  tier 3 north star (3718).
- **Four control levels:** `engineer`, `designer`, `director` (approves
  the vision at milestones, not each feel choice) and `one-shot`.
- **The floor**, at every level: money, accounts, publishing, licenses,
  and anything that leaves the machine (an upload, a push, a message).
- **Rule 1 holds per worker:** each worker works one ticket or item, one
  branch, one PR; one chat may conduct several at once, up to the
  user's agent count.
- **No token budget to ask about:** the runs use Nick's subscription.

The north star's invariant: the chat holds nothing that exists nowhere
else. `status` is the one call that rebuilds it. A recurring complaint
across the products studied is compaction silently dropping a
constraint (user reports, not measurements); no product found checks
that a constraint survived. The refusal below shows the standing rules
were printed into the chat again, not that they are followed; the
gates still catch a broken code rule. Each `shuyi-crew charter` read
gets a read id, and a call that changes state must quote one. A read id
expires at the next `compacted` journal event (written by the harness's
compaction hook) and after 25 state-changing calls, so a summary that
kept an old id is still refused, and a client with no hook rereads at
least every 25 calls (ADR-0187 §4). `engine#3917` gives the engine's
decisions ids and a standing-rules page; this ticket reads a project's
standing rules through a command its `shuyi-crew.ron` names, never the
page itself (`AGENTS.md`, rule 4), and the engine's command for it is
asked of the engine as a request (Shuyi Engine's `AGENTS.md`, *Sibling repositories*)
when this ticket needs it.

**Amended on 2026-12-13** after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08): a model plans around the limits it sees, and paces
and parallelizes when it sees elapsed time against a real limit. Three
limits were hidden from the conductor and its workers: the
subscription's usage window (what really stops a wave of several
agents), wall-clock time (a count of journal events can't tell a fast
item from a quiet stall), and a read id's remaining uses (found only by
being refused). `status` and `--ack` now show them. The planner stays
clock-free (rule 7): the clock is the CLI's output, outside the digest.
The 25 is a guess, not a measurement, so it records its provenance and
3768's rounds may test it.
A second pass the same day, against the post's harness-audit doc:
the `--ack` refusal had one message for four causes, so an agent
couldn't tell which next step applies (H4, errors as one fixed
string); it now names its cause. The read-id expiry is part of the
charter gate (the keep list: a staleness check), so its 25 may be
changed only by an eval arm, never by a project's `shuyi-crew.ron`,
and the change from ADR-0187 §4's fixed 25 is recorded as a departure.

**Either order with 3730:** if 3730 is done, `status` shows the
reader's unread message count and its open threads, each a ref; if not,
nothing to do (3730 adds them).

**Either order with 0003:** if 0003 is done, `status` shows the run's
`agents` and `sessions` caps and what bound each; if not, nothing to do
(0003 adds them).

## Nick input

None.

## Scope

**In:**
- `shuyi-crew status [--json] [--budget BYTES] [--since DIGEST]`: the
  brief (a game's) or the north star line (the engine), running items
  and their claims, the next wave with every `why`, blocked items, the
  last failing checks, the last playtest, open questions, standing rule
  ids, the next action. Default budget 6,144 bytes; deterministic order,
  no clock in the body; every detail a `ref` (`journal:E123`,
  `decision:D-0042`) with a digest; `limits` says what was cut.
- *(Cut on the move: the MCP resource `shuyi://status` and its tool in
  the engine's MCP. Shuyi Studio's mod shows the status, and `status
  --json` serves it to any other client.)*
- `shuyi-crew charter`: the standing rules verbatim, their digest and a
  read id (`R<n>`, a journal event). `status` shows the digest, never a
  read id.
- `shuyi-crew journal --compacted`: the event a harness hook writes
  after a compaction.
- Read ids bound to the worker that asked (`--as <worker>`); `shuyi-crew
  context` (3706) issues one too, since its pack prints the rules; an id
  used by another worker is refused.
- `--ack R<n>` on every call that changes state (ADR-0187 §4: `claim`,
  `land`, `answer`, `decide`, `done`, `stack`, `level`, and 3708's
  `problem --blocking`; one not built yet takes it in the ticket that
  adds it: `answer` and `level` in 3712, `done` in 3714, `stack` in
  3720, `problem --blocking` in 3708). Refused with one error code of
  Shuyi Crew's own when
  the id is missing, the charter changed since, a `compacted` event for the
  same worker came after it (the event names the worker; another
  worker's compaction expires nothing of this one's), or 25
  state-changing calls used it. 3703's `claim --staged` takes none.
  The message names the cause and its evidence, then the one next
  step: "no --ack given"; "R12 is used: 25 of 25"; "charter changed
  since R12 (digest a1b2 to c3d4)"; "compacted at E431 after R12";
  "R12 was issued to worker w2". Each ends "read `shuyi-crew charter`
  for a new id". `--json` carries the cause as a field beside the code.
  Every accepted `--ack` call prints the read id's remaining uses
  (`R12: 3 of 25 left`). The 25 is a setting with its provenance
  recorded beside it (who set it, and that no round has measured it
  yet), so 3768 can mark it for a round. It is read only from an eval
  arm's config (3717, 3768's `off_switch`), never from a project's
  `shuyi-crew.ron`; an arm may change the number but not remove the
  check. The docs page this ticket writes records the setting as a
  departure from ADR-0187 §4, which fixes it at 25, with this reason.
- **A clock beside the body.** `status` gains a `clock` block that is
  not hashed: it is left out of the digest, of `--since` and of the
  byte-identical tests. It gives now, the run's elapsed time since its
  first event, and each running, held or waiting row's wall-clock age
  since its last event (from the events' `at`), beside the event-count
  age. If 3708 or 3732 add a run or item time limit, it shows the time
  left; none is invented here.
- **The usage limit, where the harness reports it.** **Either order
  with 3708:** if 3708's `harnesses.ron` has the row "reports usage or
  rate-limit state", `status` shows `usage: <pct> of window, resets in
  <t>` beside the caps, in the unhashed block; where it doesn't, it
  shows nothing. If 3708 isn't done, nothing to do (3708 adds the row
  and this line, its either-order clause with 3705 says so). No spend cap or budget question is added (3719's
  "status shows spend" stays the games' line).
- **Open problems.** **Either order with 3708:** if 3708 is done,
  `status` lists each open problem (ref, kind, blocking or not); if
  not, 3708 adds the list when it lands.
- **Either order with 3739:** if 3739 is done, check read ids
  exhaustively with its harness over every journal of up to six
  events for two workers: refused when issued to another worker,
  before a later compaction of the same worker, before a charter
  change, or as the 26th state-changing call; accepted otherwise. If
  not, nothing to do (3739 writes it).
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 38): each running, held and
  waiting row carries its age as the number of journal events since
  its own last one (no clock in the body), so a stall shows as a
  number.

**Out (do not do):**
- Context packs: 3706. Refs on every contract answer: `engine#3707`.

**Estimated size:** about 1,200 lines (code 500, tests 500, docs 200).

**Split:** past 1,000 lines, split off the charter's read ids and the
refusal into a new ticket.

## Implementation steps

1. The status builder as a pure function in `shuyi-crew-plan` over the
   store's data, then `shuyi-crew`.
2. The charter and its digest (SHA-256 of the canonical text).
3. The ack check on the state-changing commands that exist; the error
   code, listed in Shuyi Crew's docs.
4. Docs; the `--json` answer's schema in Shuyi Crew's own
   `crates/shuyi-crew/schemas/` (never the engine's).

## Acceptance criteria

- [x] `status` on a store with 40 items fits 6,144 bytes and says what
      it cut.
- [x] Two calls on unchanged state are byte-identical.
- [x] `claim` without `--ack`, or with a read id older than the last
      `compacted` event or the last charter change, or after 25 calls,
      is refused with the code; with a fresh read id it runs.
- [x] Each refusal cause (no id, used up, charter changed, compacted,
      another worker's id) gives its own message naming the evidence,
      and `--json` names the cause.
- [x] A `shuyi-crew.ron` that sets the read-id expiry is refused or
      ignored with a note; only an eval arm's config changes it.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*
- [x] A held item's row shows its age in journal events, and the
      age grows as other events are written.
- [x] `status` shows the run's elapsed time and each row's wall-clock
      age in its `clock` block, and two calls on unchanged state a
      minute apart still have the same digest.
- [x] An accepted `--ack` call prints the read id's remaining uses.
- [ ] ~~With a fixture harness row that reports usage, `status` shows the
      usage line; without one, it shows none.~~ (not done: moved to 3708,
      whose `harnesses.ron` row it reads; 3708's either-order clause adds
      the line)
- [x] Whether the 25-call expiry earns its cost is left to a
      before/after round of 3717 or 3768; the completion notes say so.

## Tests required

- Unit: the budget cut order; the digest; each refusal.
- Snapshot: a status answer for a fixed store.

## Completion notes

Done. `shuyi-crew status [--json] [--budget] [--since] [--agents]`,
`shuyi-crew charter [--as]`, `shuyi-crew journal --compacted [--as]` and
the `--ack R<n>` gate on `land <item>` and `claim <path>...`
(`docs/status.md`, `docs/charter.md`).

- **The pure parts are the planner's.** `shuyi-crew-plan` gains
  `status` (the builder), `fit` (the budget's cut order: rule ids, then
  blocked rows, held rows, failing checks, running claims, the brief)
  and `status_text`, and `ack` (the read-id verdict over journal facts,
  each cause a `Refusal`). No clock, no float; it still builds without
  `std`.
- **The program's parts.** `charter` runs a new optional
  `commands.charter` (the standing rules as text) and journals a
  `charter-read`; a rule is a list line led by a code span, so the
  engine's standing-rules page reads as is. `status` runs a new optional
  `commands.brief`, the plan as `plan` makes it (`plan::wave`, split out
  of `plan::run`), and the journal. New journal kinds: `charter-read`,
  `ack`, `compacted` (schema v1, extended). The status schema is
  `crates/shuyi-crew/schemas/status.v1.json`, hand-written like the
  journal's and checked against real answers by `tests/status.rs`.
- **The 25** is `charter::READ_ID_USES` with its provenance printed by
  `charter`; only `SHUYI_CREW_ARM` (an eval arm's RON config,
  `(read_id_uses: Some(n))`) changes it, 0 is refused, and a
  `read_id_uses` in `shuyi-crew.ron` is refused naming `docs/charter.md`,
  which records the departure from ADR-0187 §4. Whether the 25-call
  expiry earns its cost is left to a before/after round of 3717 or 3768.
- **Deviations.** The worker defaults to the branch's name (the
  conductor, on `main`, is `main`), so `--as` is needed only off a
  branch. `R<n>` is the `charter-read` event `E<n>`'s number. A
  `--ack` that names no read is refused with a sixth cause, `unknown`.
  A project with no `commands.charter` has an empty charter and still
  needs read ids, so the check is never off. `land --break`, `floor`
  and `push-main` take no `--ack`, as ADR-0187 §4 lists only `land`
  and `claim` among the built calls. `--json` on a gated call shapes
  only its refusal. The budget counts the clock block, reserved at its
  widest so the cut never depends on the time. `playtest` and
  `questions` are in the answer but always empty: no store holds them
  yet (0039).
- **Either order:** 3730, 3708 (usage line, open problems) and 3739 are
  not done, so nothing was added for them; 0003 is done, so the cap and
  what bound it (`bound`, `sessions_bound`) are in the answer.
- The land tests now quote a fresh read id through their helpers.

Follow-ups: 0039 (`status` shows the open questions and the last
playtest, once 3710 and 3714 store them); 0040 (the journal reader
keeps going past a kind it doesn't know: an older build can't read a
journal with 3705's new kinds, found in review). The engine's profile names no
`commands.charter` yet: its standing-rules page is about 94 KB, too long
to reprint every 25 calls, so a shorter standing-rules command is to be
asked of Shuyi Engine as a request (an engine ticket, its `AGENTS.md`,
*Sibling repositories*), not written from here.
