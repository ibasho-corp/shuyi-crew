---
id: "0140"
title: "Parked: Shuyi Studio checked in a real Codex: its hooks refuse, its status line draws, and its desktop thread panel is tried"
type: feature
change: fix
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: ["0048"]
nick_input: setup
completed:
---

# 0140 — Shuyi Studio checked in a real Codex

> **Parked** (Nick, 2026-12-23, 0164): the Claude desktop app comes first,
> and it checks Studio in a real Codex. What
> 0048 built stays as it is, unchecked there. Nobody starts it until Nick
> unparks it, which sets `status: todo` and a release's milestone and drops
> `Parked:` from the title.

## Context

0048 built Shuyi Studio for Codex (`studio/plugin.json`, `studio/mcp.json`,
`studio/hooks/codex.json`, `shuyi-crew mcp`) from Codex's docs, its hook
input schema and its statusline protocol, as read on 2026-12-19. Its tests
feed the hooks Codex's documented input and drive the MCP server as the
protocol says, but no real Codex ran either: Codex and the ChatGPT desktop
app weren't installed on the machine, and installing them needs an OpenAI
sign-in, which only Nick can do. Each point below is what 0048 had to
assume.

**Ready on landing:** it waits on nothing but 0048's files and Nick's
setup below, which its session asks for when it starts.

## Nick input

**Setup:** install Codex (`npm install -g @openai/codex`, or its own
installer) and sign in with your OpenAI account; for the panel, the
ChatGPT desktop app, signed in. Then tell the session it may go on. No
credential is ever typed by the session.

## Scope

**Touches:** `studio/plugin.json`, `studio/mcp.json`, `studio/hooks/codex.json`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew/tests/mcp.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-plugins.md`, `studio/README.md`

**In:**
- Install the plugin from this checkout's marketplace (`codex plugin
  marketplace add <checkout>`, `codex plugin add shuyi-studio@shuyi-crew`)
  and check Codex reads `studio/plugin.json`, not Claude Code's manifest
  or hooks file.
- Trust its hooks, and see a `PreToolUse` hook refuse an `apply_patch` on
  a path another run holds, and a `git commit` whose staged paths a claim
  refuses, with the CLI's words; a free path passes. Note whether Codex's
  shell tool is named `Bash` on Windows too, and fix the matcher if not.
- Pick the status line in `/statusline`, and see it draw the board and
  change within a second of a journal event. Check the server's `cwd`
  (0048 assumed Codex starts a plugin's stdio server in the workspace, and
  reads a `cwd` from the statusline state's `_meta`), and that the
  `row`, `badge` and `text` elements draw at the client's
  `ui_extensions_version`. Check that Codex lists the tool from its
  `_meta["openai/ui"].entrypoints` (the shape its `create-statusline`
  skill states, read 2026-12-20), and what a release that still has the
  custom status line as an experiment asks first (0048's README says
  `/experimental`, then a restart, unseen).
- Install the plugin in the ChatGPT desktop app and see whether an MCP
  Apps `thread` panel renders in a Codex thread. If it does, write a
  ticket for the panel; if not, record what was seen.
- Correct the files, tests and `docs/studio-plugins.md` (*Codex*) where
  what Codex does differs from what 0048 assumed.

**Out (do not do):**
- Building the panel itself (a ticket of its own if it renders).
- The waiting questions as forms (3751, 0051).
- Publishing to Codex's public directory, which refuses hooks.

## Implementation steps

1. Nick's setup; then the install and the hooks.
2. The status line.
3. The desktop panel.
4. Corrections and the design page.

## Acceptance criteria

- [ ] In Codex, a trusted hook refuses an `apply_patch` on a held path and
      a `git commit` over a held staged path, with the CLI's words, and a
      free path passes.
- [ ] The terminal status line shows the board and changes within a
      second of a run's state changing, with no project command run.
- [ ] Whether the desktop thread panel renders is recorded in
      `docs/studio-plugins.md`, with the date and the versions seen.
- [ ] Every assumption 0048 named is confirmed or corrected in the files
      and their tests.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Any correction to the hook input or the MCP server's answers changes
  the goldens in `tests/hook.rs` or `tests/mcp.rs` to what Codex sent.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`.)*
