---
id: "3718"
title: "Parked: Research: Shuyi Studio, an app of our own over shuyi work: one chat, the game as the main surface, status, questions and clips, and a toolchain a non-coder never installs by hand"
type: research
milestone: "Engine: studio"
tier: 3
model: opus-5.5 / gpt-6.1-sol
effort: high
status: blocked
blocked_by: ["3717", "engine#3526", "engine#3758"]
nick_input: decision
completed:
---

# 3718 — Research: Shuyi Studio, the app

> **Parked** (Nick, 2026-11-28, `docs/decisions.md`, *the north star*): Shuyi Studio, an app of our own, is the tier 3 north star, after the harness-first studio (tier 2) and its long-horizon eval (3717). Nobody starts it until Nick unparks it. Whoever unparks it sets `status: todo` and drops `Parked:` from the title.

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

Harnesses serve an engineer. A designer and a one-shot user are served
by no coding harness: they need the game as the main surface, an inbox,
clips, and no toolchain install (Rust, and on Windows MSYS2). Roblox,
Wanaka and Rosebud own their pane; Shuyi owns none. A full app is months
of work and maintenance that never ends. Because all state is data
(3705), a view would be a view, not a second system. 3526 decides
the editor's path, which may host it.

**Billing decides whether there is an app at all** (Nick, 2026-12-08,
`docs/decisions.md`, *Shuyi Engine, Crew and Studio are never
monetized; the mod leads to an app if billing allows*). Nick sees the
mod (3721) as the starting point for a native app, "though this might
change depending on how non-CC Claude tokens are billed". What Claude
found on 2026-12-08, from secondary sources only (Hermes Agent's
provider docs and issues, news reports; Anthropic's own terms not
read): since early to mid 2026, a Claude Free, Pro or Max login is
reported banned outside Claude Code and Claude.ai, the Agent SDK is
reported to need an API key, and third-party tools that use a Claude
login are reported billed as paid extra usage, not the plan's own
quota (Hermes Agent's users were). An app that calls Claude itself
would then cost every user money, which breaks both "free" and the
rule that the runs use the user's own plan. The mod has no such
problem: it runs inside Claude's own app, on the user's plan.

## Nick input

**Decision:** the app's name ("Shuyi Studio sounds ok but we can
workshop other names", Nick, 2026-11-28) and the option to build. Nick
chose on 2026-11-28 to build it later, after the harness-first studio,
so the research is how, not whether. On the toolchain, Nick: "if the
release download doesn't violate license terms or cost money then we
can do that": the research checks each bundled tool's license against
ADR-0002 §8 (a GPL compiler in a download is the case to settle) and
otherwise has the app run 3582's `shuyi setup`, which installs the
official toolchain from its own sources.

## Scope

**Touches:** `docs/studio-app.md`

**In:**
- **First, the billing question,** against Anthropic's terms and help
  centre as they stand that day (and OpenAI's, for a Codex arm): can a
  native app run on the user's own subscription, and under what form?
  For each option below, who pays for the tokens and whether the
  vendor's terms allow it, with the page and date read. An option that
  costs the user money or breaks a vendor's terms is listed with that
  cost, not dropped, and Nick decides (the floor: money).
- From 3717's runs: where designer and one-shot arms stall (setup,
  reading status, questions, clips).
- Options with costs: no view; the mod (3721) as Shuyi Studio's
  final form, no app; a local web page served by `shuyi work` over
  `status`, questions and clips beside the harness's chat; a native app
  that drives the official `claude` program (and `codex`) under the
  user's own login, if the terms allow it; a native app that calls the
  vendors' APIs itself; the editor of 3526's path; a hosted build.
- A design page draft in Shuyi Crew's `docs/` for the chosen option
  (Shuyi Crew has no ADRs), and the tickets it needs.

**Out (do not do):**
- Building any of it.

**Estimated size:** about 500 lines (a design page draft and tickets).

## Implementation steps

1. Read each vendor's current terms and help centre on subscription
   use outside its own apps; write who pays under each option, with the
   pages and the date.
2. Read 3717's results; list the stalls with numbers.
3. Cost each option, its billing included; ask Nick.
4. Write the design page and tickets for the answer.

## Acceptance criteria

- [ ] Each option has a cost in tickets and an upkeep estimate, and
      says who pays for its tokens and whether the vendors' terms allow
      it, citing the pages read and the date.
- [ ] Nick's answer is in the design page, in his words and dated (the
      engine's `docs/decisions.md` is not edited from here).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- None (research).

## Completion notes
