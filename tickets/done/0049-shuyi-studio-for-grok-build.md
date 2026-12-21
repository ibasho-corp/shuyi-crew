---
id: "0049"
title: "Shuyi Studio for Grok Build (Cursor): the same rails in its hooks, checked in its three surfaces, and nothing printed where a malformed answer would block"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0044", "0046"]
nick_input: none
completed: 2026-12-21
---

# 0049 — Shuyi Studio for Grok Build (Cursor)

## Context

Research: `docs/research/3721-harness-plugins.md` (§1–§3, §5, §7, §8);
the shape is `docs/studio-plugins.md`. The report puts Grok Build
third: hooks for the rails, no pane.

Cursor became Grok Build on 2026-11-30. It has three surfaces: the
Agents Window (not built on VS Code), the classic editor (a VS Code
fork) and the `grok` terminal UI. A Grok Build plugin
(`.cursor-plugin/plugin.json`) carries hooks, rules, skills and MCP, but
no UI. Three things set this ticket apart from the other harnesses:

- **`preCompact` only observes,** and `sessionStart` is
  fire-and-forget, so nothing can be injected at a compaction. The
  status goes in at the next `postToolUse`, as `additional_context`:
  0042 builds that re-inject, as it builds Claude Code's and Codex's.
- **A permission hook that prints malformed JSON blocks,** even with
  exit 0. The no-`shuyi-crew.ron` path must print nothing at all, and
  every other path one well-formed answer.
- **Grok Build imports hooks from `.claude/settings.json` by default.**
  So the studio never puts a hook there (ADR-0210's rule too): each rail
  would run twice.

0044 gives the one hook entry, `shuyi-crew hook <harness> <event>`,
with Grok Build's JSON form, the claim rail's two Grok Build events,
`claim --check`, the `grok-build` row in `harnesses.ron` and the
install line. 0046 builds `studio/` and its Claude Code manifest. This
ticket puts the Grok Build plugin beside it, checks it in Grok Build's
three surfaces, and writes the row's cells from what it saw.

**Either order with 0042:** if 0042 is done, its Grok Build events
(`preCompact`, `postToolUse`, `subagentStart`) are already in
`hooks/grok-build.json`: keep them, and check the re-inject and the
ceiling in each surface beside the claim rail; if not, 0042 adds them
to this ticket's hooks file in the same one-line form and checks them
in each surface.

## Nick input

None.

## Scope

**Touches:** `studio/.cursor-plugin/plugin.json`, `studio/hooks/grok-build.json`, `studio/README.md`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/studio.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-plugins.md`

**In:**
- `studio/.cursor-plugin/plugin.json`, naming `hooks/grok-build.json`.
  Checked on the day: that one `studio/` folder holding the Claude Code
  and Grok Build manifests loads cleanly in each surface that takes a
  plugin; if not, Grok Build gets a subfolder (report §7).
- **The claim rail** in `hooks/grok-build.json`:
  `beforeShellExecution` → `shuyi-crew hook grok-build
  beforeShellExecution`, `preToolUse` matcher `Write` → `shuyi-crew
  hook grok-build preToolUse` (0044's events), each with a short
  `timeout`.
- A hook another ticket already wrote in `hooks/grok-build.json`
  (0042's, 3719's) stays as it wrote it.
- **`grok` and the Claude Code plugin:** check whether `grok` loads
  `shuyi-studio`'s Claude Code plugin as well. If it does, exactly one
  of the two answers each event.
- `harnesses.ron`'s `grok-build` row (0044 renames it): title "Grok
  Build (Cursor)", its cells written from the report's §2 and §3 and
  what this ticket checks. A cell 0042 or 0050 already wrote stays as
  it wrote it.
- The Grok Build line of 0044's `studio install`, checked by installing
  with it; the Grok Build sections of `docs/studio-plugins.md` and
  `studio/README.md`.

**Out (do not do):**
- A pane. A VS Code extension for the editor waits for 3717's eval.
- MCP Apps, MCP elicitation, or any `mcp.json` in the plugin.
- The re-inject after a compaction and the sub-agent ceiling (0042),
  and the floor (3719), in Grok Build: their tickets add their events
  to `hooks/grok-build.json`.
- Messages in Grok Build: the report puts them after 3731 (§5), which
  leaves them out and names their ticket in its follow-ups.
- Submitting to Grok Build's public marketplace (what goes public is
  Nick's).
- Any hook in a project's tracked settings, or any rule of its own: a
  hook only refuses or adds context, never answers `allow` or `ask`.
- Anything that sends data off the machine.

## Implementation steps

1. Re-read Grok Build's hooks and plugins docs on the day
   (`docs.grok.com/build/agents-window/{hooks,reference/plugins}`):
   each event's input and output fields, the `Write` tool's path field
   (*unverified* in the report), the session id's field, and whether an
   empty stdout with exit 0 passes a permission hook. If it doesn't,
   each pass prints the one answer that leaves the decision to the
   user's settings.
2. Golden fixtures of each event's input, from the docs; where they
   differ from 0044's fixtures, fix 0044's form and its goldens.
3. The manifest and `hooks/grok-build.json`, every hook with a short
   `timeout`. Load it in the Agents Window, the editor and `grok` (with
   `/hooks-trust`), and refuse one claimed write and one commit in each.
4. The `grok` check. If it loads the Claude Code plugin too, `hook
   claude-code` run by `grok` (told apart by its input or environment,
   checked on the day) prints nothing and exits 0.
5. `harnesses.ron`'s cells, the install line, the docs.

## Acceptance criteria

- [ ] ~~In each surface that loads the plugin, a commit staging a file
      another run has claimed is refused with the CLI's text, and so is
      a `Write` to it; an unclaimed write passes.~~ (not done: moved to
      0162; each hook fed the input Grok Build's docs state refuses and
      passes so, `tests/hook.rs`)
- [ ] ~~With 0042 done, after a `/compact` (or the surface's compaction)
      in each surface, the next tool call's result carries the status
      once, and the call after it carries nothing.~~ (not done: moved to
      0162; 0042's test holds it for the hook's input)
- [x] In a repository without a `shuyi-crew.ron`, every event prints
      nothing and exits 0.
- [x] Every non-empty stdout of `hook grok-build` parses as JSON in
      Grok Build's form, and no answer says `allow` or `ask`.
- [x] No file of the plugin writes or names a project's
      `.claude/settings.json`; each hooks file is named only by its own
      harness's manifest, and each of its commands names that harness.
- [x] The `grok` finding is in the completion notes; if `grok` loads
      both plugins, one claimed write gives one refusal, not two.
- [x] `harnesses.ron`'s `grok-build` row has the report's cells, each
      dated: `ClaimOnWrite` `Known` once checked here,
      `RehydrateAfterCompaction` `Known` once checked here with 0042
      done (as 0042 wrote it otherwise), `RefuseSubagentSpawn` `Known`
      (`subagentStart` deny), and the report's *unverified* ones still
      `ToVerify`.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Golden I/O per event: `beforeShellExecution` (`git commit` refused,
  another command untouched), `preToolUse` `Write` (claimed, unclaimed);
  each one again without a `shuyi-crew.ron`, asserting an empty stdout
  and exit 0.
- Every golden answer parses as JSON; none holds `allow` or `ask`.
- The manifest and hooks-file test above; the `harnesses.ron` row's
  cells.
- If `grok` loads both plugins: `hook claude-code` under `grok`'s input
  prints nothing.

## Completion notes

Shuyi Studio now runs in Grok Build from the same `studio/` folder:
`studio/.cursor-plugin/plugin.json` names `hooks/grok-build.json`, whose
claim rail is `beforeShellExecution` (30 s) and `preToolUse` matcher
`Write` (5 s), each `shuyi-crew hook grok-build <event>`, beside 0042's
four hooks, kept as it wrote them. The manifest's `mcpServers` is an
empty list: Grok Build's plugins reference says a manifest's field
replaces its folder discovery, which would otherwise start Codex's
`studio/mcp.json`.

Docs re-read on 2026-12-20: Grok Build's hooks, plugins reference and
third-party hooks pages (the Agents Window), `grok`'s hooks and
skills-plugins-marketplaces pages, and its CLI reference. Three changes
to 0044's form follow from them. `grok`'s own hooks take camelCase input
(`sessionId`, `workspaceRoot`, `toolName`, `toolInput`) and answer
`decision`/`reason`, so `hook grok-build` reads both inputs and its
refusal carries both answers in one object. `grok`'s CLI reference has
no `--trust` for `plugin install` (`--trust` and `/hooks-trust` are for
a project's own hooks), so `studio install`'s line drops it. An empty
stdout with exit 0 passes: the docs list "no output" as blocking only
under `failClosed`, which no hook sets.

**The `grok` finding:** its docs say `grok` reads Claude Code's plugins,
marketplaces and hooks with no setup, so it may run both of Studio's
manifests. Where `grok` runs `hook claude-code` (`GROK_HOOK_EVENT` in
its environment, or a camelCase `hookEventName` input), that hook now
says nothing, so one held write gives one refusal, the Grok Build
plugin's. The Agents Window imports only the hooks of `.claude/settings*.json`,
not Claude Code's plugins, so there the Grok Build plugin alone answers.
Whether `grok` reads the Grok Build manifest at all in a folder that
also holds Claude Code's is unseen; if it doesn't, 0162 flips this.

`harnesses.ron`'s `grok-build` row is titled "Grok Build (Cursor)";
`RefuseSubagentSpawn` is `Known` (`subagentStart` deny), and the other
cells stay `ToVerify`, dated, as no surface ran them.
`RehydrateAfterCompaction` stays as 0042 wrote it.

**For Nick:** no real Grok Build ran: it isn't installed here, and
installing it needs your Grok Build sign-in. 0162 asks you for that
setup, then checks the hooks in the Agents Window, the editor and
`grok`.

Coordinated: told 0122 (`af7e0abc34667c76d`), 0128 (`a6c788cfb3c24a8c7`),
0142 (`ac983d4fd45a38baf`), 0155 (`a521b9380060715e6`), 0156
(`aa7663faa8da81872`), 0161 (`a7609599fda475793`) and 3730
(`a4b307af3a5612849`) before the first edit; 0128 and 0142 share
`hook.rs` and `tests/hook.rs` (0142 `harnesses.ron` and
`studio/README.md` too) with no shared piece, and land first; 0122
shares `harnesses.ron` and `studio/README.md`, a plain merge, no order.

Follow-ups: 0162 (Studio checked in a real Grok Build, needs Nick's
sign-in).
