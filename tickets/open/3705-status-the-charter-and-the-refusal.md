---
id: "3705"
title: "shuyi work status rebuilds a chat's working memory in one budgeted answer, and a state-changing call without a fresh charter read is refused"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3703", "engine#3516", "engine#3917", "engine#3758"]
nick_input: none
completed:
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
gates still catch a broken code rule. Each `shuyi work charter` read
gets a read id, and a call that changes state must quote one. A read id
expires at the next `compacted` journal event (written by the harness's
compaction hook) and after 25 state-changing calls, so a summary that
kept an old id is still refused, and a client with no hook rereads at
least every 25 calls (ADR-0187 §4). 3917 gives the engine's decisions ids and a
standing-rules page; this ticket reads it.

**Either order with 3730:** if 3730 is done, `status` shows the
reader's unread message count and its open threads, each a ref; if not,
nothing to do (3730 adds them).

**Either order with 3733:** if 3733 is done, `status` shows the run's
`agents` and `sessions` caps and what bound each; if not, nothing to do
(3733 adds them).

## Nick input

None.

## Scope

**In:**
- `shuyi work status [--json] [--budget BYTES] [--since DIGEST]`: the
  brief (a game's) or the north star line (the engine), running items
  and their claims, the next wave with every `why`, blocked items, the
  last failing checks, the last playtest, open questions, standing rule
  ids, the next action. Default budget 6,144 bytes; deterministic order,
  no clock in the body; every detail a `ref` (`journal:E123`,
  `decision:D-0042`) with a digest; `limits` says what was cut.
- The MCP resource `shuyi://status`, and the same answer as a tool,
  since a bare MCP client need not read resources (ADR-0187 §4, §6).
- `shuyi work charter`: the standing rules verbatim, their digest and a
  read id (`R<n>`, a journal event). `status` shows the digest, never a
  read id.
- `shuyi work journal --compacted`: the event a harness hook writes
  after a compaction.
- Read ids bound to the worker that asked (`--as <worker>`); `shuyi work
  context` (3706) issues one too, since its pack prints the rules; an id
  used by another worker is refused.
- `--ack R<n>` on every call that changes state (ADR-0187 §4: `claim`,
  `land`, `answer`, `decide`, `done`, `stack`, `level`; one not built
  yet takes it in the ticket that adds it: `answer` and `level` in
  3712, `done` in 3714, `stack` in 3720). Refused with a new problem
  code and its `explain` text ("read `shuyi work charter`") when the
  id is missing, the charter changed since, a `compacted` event for the
  same worker came after it (the event names the worker; another
  worker's compaction expires nothing of this one's), or 25
  state-changing calls used it. The pre-commit hook's
  `claim --staged` (3703) takes none.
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
- Context packs: 3706. Refs on every contract answer: 3707.

**From 3434 (done):** the server answers `resources/list` and
`resources/read` on both protocols (`Server::resources` in
`crates/cli/src/mcp/server.rs`, the entries and texts in
`crates/cli/src/mcp/resources.rs`: `list` and `read`). Serve
`shuyi://status` there, beside `shuyi://learn/<path>` and
`shuyi://schema/<name>`. Its resources are static, so `initialize` and
`server/discover` declare `resources: {}`; `listChanged` (and its
notification) is this ticket's to add.

**Estimated size:** about 1,200 lines (code 500, tests 500, docs 200).

**Split:** past 1,000 lines, split off the MCP resource and tool into a
new ticket.

## Implementation steps

1. The status builder as a pure function in `shuyi-work` over the store's
   data, then the CLI.
2. The charter and its digest (SHA-256 of the canonical text).
3. The ack check on the state-changing commands that exist; the
   problem code with `cargo xtask` codes listing.
4. The resource and the tool; docs; schema in `crates/cli/schemas/`.

## Acceptance criteria

- [ ] `status` on a store with 40 items fits 6,144 bytes and says what
      it cut.
- [ ] Two calls on unchanged state are byte-identical.
- [ ] `claim` without `--ack`, or with a read id older than the last
      `compacted` event or the last charter change, or after 25 calls,
      is refused with the code; with a fresh read id it runs.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*
- [ ] A held item's row shows its age in journal events, and the
      age grows as other events are written.

## Tests required

- Unit: the budget cut order; the digest; each refusal.
- Snapshot: a status answer for a fixed store.

## Completion notes
