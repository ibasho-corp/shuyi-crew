---
id: "0162"
title: "Parked: Shuyi Studio checked in a real Grok Build: its hooks refuse in the Agents Window, the editor and grok, and grok answers each call once"
type: feature
change: fix
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: ["0049"]
nick_input: setup
completed:
---

# 0162 — Shuyi Studio checked in a real Grok Build

> **Parked** (Nick, 2026-12-23, 0164): the Claude desktop app comes first,
> and it checks Studio in a real Grok Build.
> What 0049 built stays as it is, unchecked there. Nobody starts it until Nick
> unparks it, which sets `status: todo` and a release's milestone and drops
> `Parked:` from the title.

## Context

0049 built Shuyi Studio for Grok Build (`studio/.cursor-plugin/plugin.json`,
`studio/hooks/grok-build.json`) from Grok Build's hooks, plugins,
third-party hooks and Terminal UI docs, as read on 2026-12-20. Its tests
feed `shuyi-crew hook grok-build` each event's documented input, but no
real Grok Build ran it: Grok Build isn't installed on the machine, and
installing it needs a Grok Build sign-in, which only Nick can do. Each
point below is what 0049 had to assume:

- **Which manifest each surface reads** in the one `studio/` folder that
  also holds Claude Code's (`.claude-plugin/plugin.json`) and Codex's
  (root `plugin.json`, Agent Plugins). Grok Build's plugins reference
  says formats are "identified by their manifest location", but not which
  wins when a folder has several. If one doesn't load cleanly, Grok Build
  gets a subfolder (research 3721 §7).
- **`grok` and the Claude Code plugin.** `grok`'s docs say it reads Claude
  Code's plugins and hooks with no setup. 0049 made `hook claude-code`
  say nothing when `grok` runs it (`GROK_HOOK_EVENT` in its environment,
  or a camelCase `hookEventName` input), so the Grok Build plugin's hook
  is the one that answers. If `grok` loads only the Claude Code plugin,
  that leaves `grok` with no rail, and the choice flips.
- **`grok`'s form for a Grok Build plugin's hook.** `grok`'s own hooks
  take camelCase input and answer `decision`/`reason`; the Agents Window
  answers `permission`/`user_message`. `hook grok-build` reads both
  inputs and writes both answers in one object. Whether each surface
  passes over the other's fields is unseen.
- **The `Write` tool's path field** (unnamed in the docs; 0049 reads
  `file_path`, `path`, `target_file` and others).
- **An empty stdout with exit 0** passes a permission hook (the docs list
  "no output" as blocking only with `failClosed`).
- **The install line**, `grok plugin marketplace add
  ibasho-corp/shuyi-crew && grok plugin install shuyi-studio` (the CLI
  reference lists both, with no `--trust`), and how the Agents Window and
  the editor install a plugin from this repository's marketplace.
- **The re-inject after a compaction** (0042's `preCompact` and
  `postToolUse`): `grok`'s docs say a passive event's stdout is ignored,
  so the re-inject may reach the agent in the Agents Window only.

**Ready on landing:** it waits on nothing but 0049's files and Nick's
setup below, which its session asks for when it starts.

## Nick input

**Setup:** install Grok Build (the desktop app, which holds the Agents
Window and the editor, and the `grok` terminal UI) and sign in with your
Grok Build account. Then tell the session it may go on. No credential is
ever typed by the session.

## Scope

**Touches:** `studio/.cursor-plugin/plugin.json`, `studio/hooks/grok-build.json`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/studio.rs`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/harnesses.ron`, `docs/studio-plugins.md`, `docs/studio-hooks.md`, `studio/README.md`

**In:**
- Install the plugin from this checkout in each surface (the install
  line in `grok`; the Agents Window's local plugin folder or its
  marketplace) and check, with `grok inspect --json` and the Agents
  Window's Hooks output channel, which manifest and which hooks file each
  reads.
- In each surface that loads it, see a `Write` to a path another run
  holds refused with the CLI's words, a `git commit` staging such a path
  refused, and a free write pass; trust project hooks with `/hooks-trust`
  where `grok` asks.
- In `grok`, see whether the Claude Code plugin's hooks run too, and that
  one held write gives one refusal, not two; flip 0049's choice if `grok`
  loads only the Claude Code plugin.
- After a `/compact` (or the surface's compaction), see whether the next
  tool call's result carries the status once.
- Correct the files, tests, `harnesses.ron`'s `grok-build` cells
  (`ClaimOnWrite` and `RehydrateAfterCompaction` `Known` once seen, each
  dated) and the docs where Grok Build differs from what 0049 assumed.

**Out (do not do):**
- A pane, or a VS Code extension for the editor (3717's eval).
- Submitting to Grok Build's public marketplace (what goes public is
  Nick's).

## Implementation steps

1. Nick's setup; then the install in each surface.
2. The claim rail, then the double-load check in `grok`.
3. The compaction re-inject.
4. Corrections, cells and docs.

## Acceptance criteria

- [ ] In each surface that loads the plugin, a commit staging a held path
      and a `Write` to one are refused with the CLI's text; an unclaimed
      write passes.
- [ ] In `grok`, one held write gives exactly one refusal.
- [ ] Which manifest each surface reads, and whether the re-inject
      arrives, is recorded in `docs/studio-plugins.md`, with the date and
      the versions seen.
- [ ] Every assumption 0049 named is confirmed or corrected in the files
      and their tests.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Any correction to the hook input or answer changes the goldens in
  `tests/hook.rs` to what Grok Build sent.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`.)*
