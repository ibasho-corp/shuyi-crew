---
id: "3721"
title: "Research: harness plugins and mods that turn Claude Code, Codex and Cursor into the studio's one pane: status, questions, clips and the work graph beside the chat, and hooks that keep the agent on the studio's rails"
type: research
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["engine#2923", "engine#3758"]
nick_input: sign-off
completed: 2026-12-15
---

# 3721 — Research: harness plugins and mods for the studio

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, 2026-11-28 (`docs/decisions.md`, *the north star*), on how the
studio reaches users: "harnesses first, shuyi app later … harnesses
should then include i.e. plugins / mods that fundamentally shift the UI
of the harness and behavior not just skills and mcps."

Today Shuyi reaches a harness three ways, and none changes its UI:

- the skill pack, also packaged as a Claude Code plugin
  (`.claude-plugin/marketplace.json`, source `./skills`);
- the MCP server (`shuyi mcp`, registered by `shuyi mcp install` for
  Claude Code, Cursor, VS Code and Gemini CLI, `docs/contract.md`);
- the template's `AGENTS.md`.

The harnesses offer more than that. Claude Code's plugins carry hooks
(before and after a tool call, at a prompt, at a session's start and
end), slash commands, agents, output styles, a status line and MCP
servers together; its desktop app has mods that add panes, bands and
toasts beside the chat. Codex has hooks, profiles and its own config;
Cursor has rules, hooks and extensions (it is a VS Code fork, so a VS
Code extension can add views). A studio that keeps the game's state as
files (ADR-0187 §1, 3705) can show that state in the pane the user
already works in, and its hooks can refuse what the studio forbids
before the agent does it.

ADR-0187 sets the studio's architecture: state as data, a pure planner,
and thin adapters that call `shuyi work` and hold no logic of their own.
Its §6 matrix (checked 2026-12-01) says what each harness offers the
adapters; this research starts from it and decides how each harness
carries the studio, so that the harness-first studio feels like one
product, not a pile of skills.

Since 2026-12-02 (`docs/decisions.md`, *the studio's layers serve the
engine too*), the surfaces serve the engine's own sessions as
well: Nick works the engine's tickets in Claude Code in parallel, and a
pane showing the running tickets, why each waits, and the messages
between sessions (3730) helps there first.

**Either order with 3731:** if 3731 is done, the research reads its
message hooks as a rail already built, and says whether the plugin
carries them; if not, it plans them among the rails, and 3731 builds
them in the shape its design page chose.

**Either order with 3751:** if 3751 is done, the question inbox reads
its `shuyi work questions --json` (each waiting item's latest revision,
the revisions' whys, what its answer frees, hands-off's unposted ones);
if not, plan the inbox on that answer as 3751 names it, and 3751 adds
the waiting questions to the build ticket.

## Nick input

**Sign-off:** Nick reads the report's recommended plugin shape for Claude
Code (the harness he uses) and says whether it is the "fundamental
shift" he meant, before its build tickets are written.

## Scope

**In:**
- **What each harness lets a plugin do**, read from each harness's own
  docs at the time of the research, with the version: Claude Code (CLI
  and desktop app: plugins, hooks, slash commands, agents, output styles,
  status line, desktop mods), Codex (CLI and app), Cursor, and VS Code
  extensions as Cursor's path. For each: what it can show beside the
  chat, what it can intercept or refuse, what it can run on a schedule
  or an event, how it is installed and updated, and its license and
  terms for a free, open-source plugin.
- **The studio's surfaces, per harness:** a panel or status line for
  `shuyi work status` (3705); the question inbox at the user's level
  (3712), with buttons that answer it; clips and side-by-side
  comparisons (3713) shown inline; the work graph's waves and the
  reasons an item waits (3701, 3568); the control level switch
  (3710); and the messages between running sessions, with buttons that
  answer them (3730). Each surface for a game's repository and for the
  engine's, the engine's tickets in place of a game's items.
- **The studio's rails as hooks:** refusing a state-changing call
  without the charter's digest (3705) before the tool runs; refusing a
  write to a file another worker has claimed (3703); running the
  game's checks after an edit (3486); and stopping at the floor (money,
  accounts, publishing, licenses, anything that leaves the machine).
  Each rail already holds without a hook, in the CLI or a git hook
  (ADR-0187 §6); a harness hook adds the same refusal earlier, never a
  rule of its own, and leaves the harness's permission mode the user's.
- **One source, several harnesses:** how much can be one package (the
  engine's skill pack and MCP are already shared, Shuyi Engine's
  `AGENTS.md`'s *Shared instructions and skills*) and what must be per
  harness; how a user installs the right one (a `shuyi work` command of
  Shuyi Crew's; `shuyi new` installing it beside `shuyi mcp install` is
  the engine's half, a request to the engine if the report wants it).
- **The cost of upkeep:** each harness's change rate over the last year
  (breaking plugin API changes), and what a broken plugin does to a
  user's session.
- **Output:** `docs/research/3721-harness-plugins.md` (Shuyi Crew's), a
  design page draft in Shuyi Crew's `docs/` for the shape chosen (Shuyi
  Crew has no ADRs), and build tickets (one per harness, each one PR),
  written with the `write-ticket` skill.

**Out (do not do):**
- Building any plugin.
- Shuyi Studio, an app of our own (3718, tier 3).
- Telemetry of any kind (Nick, 2026-11-28: none, not even opt-in): a
  plugin sends nothing anywhere.

**Estimated size:** about 600 lines (the report 350, the design page draft 100,
the tickets 150).

## Implementation steps

1. Start from ADR-0187 §6's matrix: check its "to verify" cells, then
   read each harness's plugin, hook and extension docs past it; record
   what each can do in a table, with links and versions.
2. Sketch the studio's surfaces and rails for Claude Code first, then
   map them to Codex and Cursor, naming what each can't do.
3. Write the report, the design page draft and the build tickets.

## Acceptance criteria

- [x] The report has the per-harness table, the surfaces and rails per
      harness, and the upkeep numbers, each with a source.
- [x] The build tickets exist in `tickets/open/`, each one PR, with
      `blocked_by` on the studio tickets they show (ADR-0187 names
      which ticket builds each part).
- [x] Nick's sign-off is in the completion notes.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- None (research).

## Completion notes

**What was done** (2026-12-15):
- [`docs/research/3721-harness-plugins.md`](../../docs/research/3721-harness-plugins.md):
  the per-harness table (Claude Code 2.1.345, Codex `rust-v0.177.4`,
  Grok Build 3.34, VS Code 1.150), ADR-0187 §6's matrix and
  `harnesses.ron`'s `ToVerify` cells re-checked, the surfaces and rails
  per harness, what the CLI lacks, one source for three harnesses, the
  upkeep numbers, and Nick's review of the pane. Each claim has its
  source; the lead fetched and checked the ones the design rests on.
- [`docs/studio-plugins.md`](../../docs/studio-plugins.md): the design
  page draft for the shape chosen.
- [`docs/research/3721-pane-sketches/`](../../docs/research/3721-pane-sketches/):
  the four sketches Nick reviewed, each a standalone page, with the
  designers' alternates.
- Build tickets 0044 to 0050, and "From 3721" notes in the tickets the
  findings belong to (0015, 0039, 0042, 3710, 3712, 3719, 3730, 3731,
  3732, 3737, 3751) and in `studio/README.md`.

**Findings worth knowing:**
- Claude Code has had mods since 2.1.286/2.1.287: a plugin can dock a
  pane beside the chat in the terminal, the desktop app and VS Code. That
  is the shift. The rails go in the plugin's settings hooks, not in the
  mod: under the mods guard (managed settings, Team or Enterprise login)
  a user mod's hooks on settings events don't run.
- Cursor is now Grok Build (2026-11-30) and its plugins draw no UI.
  Codex has plugins and hooks, but each hook runs only once the user
  trusts it, again after every update.
- ADR-0187 §6 says each rail already holds without a hook. Running the
  CLI showed that holds for the charter refusal and `push-main` only:
  nothing runs `claim --staged` today, so the plugin is the claim rail's
  first real home (0044, 0046).
- ADR-0187 §6's Codex cell on elicitation is wrong: it reaches the user
  under the default `on-request` policy.

**Deviations:**
- *Sign-off before the tickets, in four rounds.* Nick asked for a sketch
  of the pane and for clips that move, then reviewed four versions
  (report §10). The design changed with each: a goal instead of a count,
  the crew as a studio map of pixel workers inspired by the Lot Map and
  Habblaud mods, clips at full rate, the next work in the groups the
  conductor names, the level
  slider, and no ids in anything the user reads.
- *The model decides, the code records.* Nick, on how a goal becomes
  work: "basically LLM should be able to do everything fairly dynamically
  w/o much issue." The conductor picks a goal's tickets, its title and
  its groups; the CLI stores them; no resolver or area field is built.
- *More than one ticket per harness.* The harness tickets (0046 Claude
  Code, 0048 Codex, 0049 Grok Build) stand on two CLI tickets every
  harness needs (0044 the hook command, 0045 the pane's snapshot); clips
  (0047) and the usage-window cap (0050) are their own PRs.
- *No VS Code extension ticket* for Grok Build's editor: it waits for
  3717's eval, which says whether the studio is used there.
- *Gates:* `cargo nextest run --workspace` and `cargo test --workspace
  --doc` stand for this ticket's `cargo test --workspace`, as `AGENTS.md`
  rule 9 runs them; `cargo xtask ticket-lint` too.

**Nick's sign-off** (2026-12-15, on `pane-v4.html`): "v4 non isometric
looks quite nice and I think any more refinement can come after it
ships".

Follow-ups: 0044, 0045, 0046, 0047, 0048, 0049, 0050 (written here).
