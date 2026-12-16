---
id: "0066"
title: "Crew vends the announce mechanism: `shuyi-crew announce` picks the peers and writes the messages from the project's own commands, one line in a skill replaces the copied step, and the engine consumes it from a pinned release and deletes its own"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: todo
blocked_by: ["0065", "0022", "0064"]
nick_input: none
completed:
---

# 0066 — Crew vends the announce mechanism

## Context

Nick, 2026-12-15 (`docs/decisions.md`): announcing is core to Crew, so a
copied skill file is not enough; Crew vends a more robust mechanism, the
engine pins it, and "Engine can rm its custom solution". Today the
mechanism is the engine's own: `work-ticket` §2/§3 and `cargo xtask
tickets peers` there, copied here by 0065.

Why a copied skill file is weak: it drifts from its twin, each
repository's eligibility rules and message shapes are re-implemented
in `xtask`, and a session that skips the prose skips the announce. The
dependency runs Crew to Engine in the sense Nick means: Crew gives, the
engine consumes a pinned Crew release (`docs/crew-pins.md` there; 0006
carries releases to the engine). Crew still has no dependency on the
engine (`AGENTS.md` rule 4).

How it relates to 3730 and 3731 (`say`, `inbox`, hooks): they are the
journal-backed channel, addressed by resources, and need the journal.
This ticket is the harness-messaging channel that works with no run and
no journal, for single-ticket sessions, and it does not wait on them.
Both keep the same message shapes (`[shuyi-intent]`, `[shuyi-reply]`,
`Coordinated:`), so when 3730/3731 land, `announce` sends through `say`
and the hook delivers it, with the command and the one-line skill step
unchanged. (3730 and 3731 named `engine#3758` as a blocker; that ticket is
done, so both drop it.)

## Nick input

None.

## Scope

**In:**
- **`shuyi-crew announce <item> --me <session> [--sessions <file>|-]
  --json`**: reads the harness's session list (its JSON, on stdin or in
  a file), picks the peers to tell, and prints for each its address and
  the exact `[shuyi-intent]` message (files from the project's
  `footprint` command, `docs/shuyi-crew-ron.md`; the session sends
  them with its harness's messaging, which a CLI cannot do). It also
  prints the `Coordinated:` line for the PR body, and for an
  unreachable peer takes `--failed <address>:<words>` to print it.
  Free text from peers is data, never printed unescaped.
- **Eligibility without parsing project files** (`AGENTS.md` rule 4):
  which session works which item comes from `shuyi-crew.ron`'s
  commands (a new optional, additive field in schema version 1, for
  example how a branch or title names an item, and an `items` or
  `done` answer), and from the journal and claims where they exist.
  The engine's rules (another repository, no item, done, merged,
  self) are the reasons it prints.
- **Vended skill step**: one short block Crew ships (`skills/announce/`
  in this repository, or printed by `shuyi-crew announce --step`) that a
  project's `work-ticket` includes as one line, so the prose is the
  binary's, versioned with the pin. Crew's own `work-ticket` uses it
  and 0065's copied text and `xtask tickets peers` go.
- **Release**: the change ships in a Crew release the engine can pin
  (0006); the docs say which `shuyi-crew.ron` field and version it needs.
- **Engine follow-up, named here and written in the engine
  repository by an Engine session** (this ticket does not change it):
  `engine#NNNN`, "the engine consumes Crew's vended announce": move the
  pin to the release; add the `shuyi-crew.ron` field; replace
  `work-ticket` §2/§3 with the one-line step; delete `cargo xtask
  tickets peers` and `crates/xtask/src/tickets/peers.rs`; keep the
  `Coordinated:` PR-body gate reading the same line. It is not a
  blocker here, and this ticket lands without it.

**Out (do not do):**
- Editing `D:\shuyi-engine` or opening anything on the engine.
- `say`, `inbox` and the hooks: 3730, 3731.
- A message server of any kind (ADR-0187 §8).

## Implementation steps

A suggested plan.

1. The `announce` command and its schema (`docs/schemas/`), with the
   ron field.
2. Port 0065's eligibility tests onto it, fixture-driven.
3. The vended step; swap Crew's `work-ticket` to it; delete the copy
   and `peers`.
4. Write the `engine#` follow-up text into the completion notes for the
   Engine session.

## Acceptance criteria

- [ ] `announce --json` on a session-list fixture prints each peer's address, message and the `Coordinated:` line, and a reason per left-out session.
- [ ] No Rust code here reads a project's ticket files or branches except through `shuyi-crew.ron`'s commands.
- [ ] Crew's `work-ticket` announces through the vended step; 0065's copy and `xtask tickets peers` are gone.
- [ ] The completion notes carry the engine follow-up, complete enough for an Engine session to write it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: eligibility, one case per reason; unescaped free text refused.
- Integration: `announce` against a fixture project's `shuyi-crew.ron`.

## Completion notes
