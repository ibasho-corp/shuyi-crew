---
id: "0048"
title: "Shuyi Studio for Codex: the same rails in Codex's hooks, a status line in its terminal and the waiting questions as forms"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0044", "0046"]
nick_input: none
completed: 2026-12-20
---

# 0048 — Shuyi Studio for Codex

## Context

Research: `docs/research/3721-harness-plugins.md` (§2, §3, §5, §7, §8,
§9); design: `docs/studio-plugins.md`, *Codex and Grok Build*. Codex is
the second harness, after Claude Code.

What Codex gives a plugin, read 2026-12-15 (`rust-v0.177.4`):

- **Plugins** since 0.110.0: skills, MCP servers and hooks. The manifest
  is a root `plugin.json` in the Agent Plugins format, with
  `.codex-plugin/plugin.json` as a fallback. Codex reads
  `.claude-plugin/marketplace.json`.
- **Hooks**, stable since 0.124.0: `PreToolUse` on `apply_patch` and
  `Bash` refuses with `permissionDecision: "deny"` or exit 2; `ask` is
  unsupported. A hook runs only once the user trusts it, and **trust is
  per content hash: every change to the hooks file asks again**. Until
  then the hook is skipped and the CLI's own checks hold.
- **A status line** in the terminal UI, fed by an MCP server (the
  `openai/ui` statusline entrypoint). Experimental in 0.177.4, on by
  default on `main`. Read-only.
- **Elicitation reaches the user** under the default `on-request`
  policy; it is refused under `never`, or under a granular policy with
  `mcp_elicitations = false`. ADR-0187 §6's Codex cell said otherwise
  and was wrong (report §1).
- **The desktop app** is a view inside the ChatGPT desktop app. MCP Apps
  can draw `thread`, `global` and `file` panels. Whether a locally
  installed plugin's panel renders in a Codex thread is not known.
- **The public directory refuses plugins with hooks**, so Shuyi Studio
  ships only through this repository's marketplace.
- **Upkeep:** 132 stable releases in a year, 18 touching a plugin
  (report §8). A hook that errors is reported and the action proceeds.

0044 gives `shuyi-crew hook <harness> <event>` and `claim --check`;
0045 the store-only snapshot, `status --pane --json`; 0046 the
`studio/` package and its marketplace. Every hook here is one line,
`shuyi-crew hook codex <event>`, so the logic lives in the CLI. That
also keeps the hooks file's hash stable: updating `shuyi-crew` changes
no hook, and the user is asked to trust again only when the hooks file
itself changes.

**Either order with 0042:** if 0042 is done, its Codex hooks
(`SessionStart` on `compact`, `PreToolUse` on `spawn_agent`) are in
`hooks/codex.json` already, each `shuyi-crew hook codex <event>`: keep
them; if not, 0042 adds them there in that form.

**Either order with 3731:** if 3731 is done, its Codex message hooks
are in `hooks/codex.json` already: keep them; if not, 3731 adds them
there in the same one-line form.

**Either order with 0050:** if 0050 is done and its check found that
Codex's hook input carries a window, add `PostModelRequest` to
`hooks/codex.json` as `shuyi-crew hook codex PostModelRequest`, which
records the reading in process; if not, 0050 adds it in that form.

**Either order with 3751:** the forms offer only the items `questions
--json` marks `posted: true`, never one held by the limit of three or
by hands-off. If 3751 is done, the MCP server offers its posted waiting
questions as forms; if not, build the server with its status line
only, and 3751 adds the forms here, posted ones only.

**Either order with 0051:** each form shows the question's `context`,
each option's `effect`, and every ticket id the question names drawn as
its title, all from `questions --json`. If 0051 is done, build the forms
with them; if not, 0051 adds them to the forms.

## Nick input

None.

## Scope

**Touches:** `studio/plugin.json`, `studio/hooks/codex.json`, `studio/codex/`, `studio/README.md`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/harnesses.ron`, `docs/studio-plugins.md`, `crates/shuyi-crew/tests/mcp.rs`

**In:**
- **The manifest**, in `studio/` beside the others: a root `plugin.json`
  in the Agent Plugins format naming `hooks/codex.json` and the MCP
  server, so no harness reads another's format. Check on the day that
  Codex and Claude Code both load `studio/` cleanly (neither reads the
  other's manifest or hooks file); if not, Codex's manifest goes in
  `studio/codex/`. The marketplace entry Codex reads points at it.
- **The claim rail** in `hooks/codex.json`: `PreToolUse` on
  `apply_patch` (`claim --check` on the patch's paths, deny only what a
  claim would refuse) and on `Bash` whose command is `git commit`
  (`claim --staged`, deny on refusal). Each hook only denies or adds
  context, and sets a short `timeout` (Codex's default is 600 s). A
  hook another ticket already wrote in the file (0042's, 3731's,
  3719's, 0050's) stays as it wrote it.
- **`shuyi-crew mcp`**, a stdio MCP server:
  - the **status line**, from 0045's snapshot: a dot per piece in its state's colour, "3 of 13 landed",
    "1 needs you". It never runs the project's commands, and it updates
    when the snapshot's digest changes.
  - the **waiting questions as elicitation forms**, one at a time,
    through a tool the chat calls. It offers only the items `questions
    --json` marks `posted: true`; a held one (the limit of three,
    hands-off) is never offered. The tool returns the person's answer
    as its result; the chat, which holds the read id, runs `answer`
    (`via: conductor-chat`). Each form shows the question's context,
    each option's effect, and named ids as their titles (the clause
    with 0051). The server changes no state. A floor answer
    waits on 3712's decision.
  - in a repository without a `shuyi-crew.ron`, an empty status line and
    no tools (`AGENTS.md`, rule 6). It sends nothing off the machine.
- **The desktop thread panel, checked.** Install the plugin locally and
  see whether an MCP Apps `thread` panel renders in a Codex thread of
  the ChatGPT desktop app. If it does, it shows the status line's
  snapshot, read-only. If not, record what was seen and why in the
  completion notes and the design page.
- **`harnesses.ron`'s Codex cells** written from the report's §3, each
  checked again on the day with its date and source. A cell 0042 or
  0050 already wrote stays as it wrote it.
- `studio/README.md`'s Codex install line, and its note that each update
  of the hooks file asks for trust again.

**Out (do not do):**
- A pane: Codex has nothing like a mod's.
- Grok Build: 0049.
- The compaction re-inject and sub-agent ceiling (0042), the messages
  and `codex queue` delivery (3731), the floor hook (3719): each adds
  its Codex hook to `hooks/codex.json` in the same one-line form.
- Publishing to Codex's public directory, which refuses hooks.
- Any `ask` or `allow` answer, or a change to Codex's approval policy.

## Implementation steps

1. Re-read Codex's plugin, hooks, statusline and elicitation docs and
   source on the day; note any change from the report.
2. The manifest and `hooks/codex.json`; the two-harness load check.
3. `shuyi-crew mcp`: JSON-RPC over stdio, with no async runtime and no
   MCP crate (a dependency would bring licences and an upgrade path for
   one small loop). The status line, then the question forms.
4. The desktop panel check, and the panel if it renders.
5. The `harnesses.ron` cells, the README and the design page.

## Acceptance criteria

- [ ] ~~In Codex, a trusted plugin's `PreToolUse` hook refuses an
      `apply_patch` on a path another run has claimed exclusively,
      with the CLI's words, and refuses a `git commit` whose staged
      paths a claim would refuse.~~ (not done: moved to 0140; the
      hook's answers to Codex's documented input are tested here)
- [x] In a repository without a `shuyi-crew.ron`, every hook prints
      nothing and exits 0, and `shuyi-crew mcp` offers no tools.
- [x] Every command in `hooks/codex.json` is `shuyi-crew hook codex
      <event>`; no hook answers `allow` or `ask`.
- [ ] ~~The terminal status line shows the snapshot's line and changes
      within one poll of a run's state changing, with no project command
      run.~~ (not done: moved to 0140; the server's answer, and its change
      on the next read after a journal event with no project command run,
      are tested here)
- [ ] ~~With 3751 done, a posted waiting question arrives as a form under
      `on-request`, a held one never does, and its answer is recorded
      `via: conductor-chat` by the chat's `answer`, not by the server.~~
      (not done: moved to 3751, which isn't done)
- [ ] ~~With 0051 done, a form shows the question's context and each
      option's effect, and draws a named id as its ticket's title.~~
      (not done: moved to 0051, which isn't done)
- [x] No string the status line, a form or the panel draws holds an id,
      a branch, a path or a hold code.
- [x] The desktop panel is built, or the notes say why not.
- [x] Codex's `harnesses.ron` cells carry the report's findings, each
      dated; none still reads "MCP elicitation only with a granular
      approval policy".
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Golden hook I/O through 0044's harness: Codex's `PreToolUse` input
  for `apply_patch` and for `Bash` `git commit`, each claimed and
  unclaimed, and without a `shuyi-crew.ron`; the expected stdout and
  exit code.
- A test that reads `hooks/codex.json` and fails on any command not of
  the one-line form.
- `shuyi-crew mcp` over a fixture store: `initialize`, the status line
  resource, its update after a journal event, and an elicitation round
  trip with an accepted, a declined and a cancelled answer; a fixture
  item with `posted: false` is never offered.
- 0044's user-text check (ids, branches, paths, hold codes), run over the
  status line and the forms.
- `shuyi-crew harness --json` shows Codex's cells as written.

## Completion notes

Shuyi Studio now runs in Codex from the same `studio/` folder:
`studio/plugin.json` (the Agent Plugins manifest Codex reads first; its
`extensions["com.openai"].hooks` names `hooks/codex.json`),
`studio/mcp.json` (the stdio server `shuyi-crew mcp`) and
`studio/hooks/codex.json` (`PreToolUse` on `^apply_patch$`, 5 s, and on
`^Bash$`, 30 s, each `shuyi-crew hook codex PreToolUse`). The hook logic
was 0044's already; Codex's input as its schema states it (a string in
`tool_input.command` for both tools) is now tested, claimed and
unclaimed. `claude plugin validate --strict studio` lists none of
Codex's files, so Claude Code reads only its own.

`shuyi-crew mcp` (`crates/shuyi-crew/src/mcp.rs`) is JSON-RPC over
stdio with no new dependency. Its one tool, `status_line`, is Codex's
statusline entrypoint (`_meta["openai/ui"].entrypoints`), and each
`resources/read` answers a UI tree from the board `status --pane` reads, now shared as
`status::pane_snapshot`. Codex's badges have five colours, not the
pane's six, so a snag is a cross in the colour of needs-you. Codex pulls
the line about once a second rather than being pushed, so "updates when
the digest changes" is each read answering the current board. The
project is the `cwd` the statusline state names, else the server's own
folder. The forms are not built: 3751 and 0051 aren't done, and each
adds its part to this server.

Docs re-read on 2026-12-19: Codex's plugins, hooks and CLI reference,
its `create-statusline` skill, its `pre-tool-use` input schema and
`codex-mcp/src/elicitation.rs`. The `harnesses.ron` cells carry what
they and the report say, each dated.

**For Nick:** the desktop thread panel isn't built and no real Codex
ran: neither Codex nor the ChatGPT desktop app is installed here, and
installing them needs your OpenAI sign-in. 0140 asks you for that setup
and then checks the hooks, the status line and the panel in Codex.

`studio/hooks/codex.json` is also written by 0042 (its `SessionStart`,
`spawn_agent` and `SubagentStop` hooks): agreed with 0042 that whichever
lands second keeps both sides' entries, all in the one-line form.

Coordinated: told 0042 (`a321f459d7a54468f`), 0119 (`ace503cd4bb917cf6`),
0120 (`a8c44c2383a8dc054`) and 0121 (`a3ca95e4c4801247d`) before the
first edit after the pause, and their replacement workers
(`af1664050172d43c4`, `a9db088016537b004`, `aa4f80406250a2be0`,
`aa47ea55c0a253918`) before its next edit; agreed the shared
`codex.json` split with 0042, no order; 0120 adds one line to
`main.rs`'s SUBCOMMANDS, a plain merge; released 43 claims that merging
`origin/main` had taken (0145).

CodeRabbit's review of the pull request: the tool's metadata now has
the `entrypoints` list Codex's `create-statusline` skill states (it was
`type` and `resourceUri` directly under `openai/ui`, which Codex would
have passed over); a line past the cap is skipped without being kept; a
read no longer makes a store the project doesn't have; and a folder's
remembered root is asked of git again once the folder lies in another
checkout. That the hook checks only the first `git commit` of a shell
call is 0044's, in every harness: 0139.

Follow-ups: 0140 (Studio checked in a real Codex, needs Nick's sign-in),
0145 (a merge of main claims only the branch's own paths), 0139 (the
commit hook checks every commit of a shell call), 3751 and 0051 (the
question forms).
