---
id: "0044"
title: "`shuyi-crew hook` is the one command every Shuyi Studio hook calls: it finds the project, fails open, speaks each harness's JSON, and checks a claim without making one"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0044 — Every Studio hook calls `shuyi-crew hook`

## Context

Research: docs/research/3721-harness-plugins.md (§5, §6 items 1, 3, 9
and 13, §7, §10 item 6); the design is
[`docs/studio-plugins.md`](../../docs/studio-plugins.md).

Shuyi Studio's rails are the harnesses' settings hooks, and the plugin
holds no logic (ADR-0187 §6). Each harness has its own hook JSON:
Claude Code and Codex share one shape, and Grok Build (Cursor until
2026-11-30) has another, whose permission hooks **block on malformed
JSON even with exit 0**. The CLI reads `shuyi-crew.ron` only from the
current folder, and a hook's folder is wherever the session stands. So
the harness's I/O, finding the root, the fail-open rule and the input
cap go in one command, written once with tests, and every hook file
calls it.

The claim rail has no home yet: nothing runs `claim --staged` today
(§5), so the plugin is its first. It also needs a check that claims
nothing: `claim <path> --ack` spent a read id even when refused
(observed in 3721), and `claim --staged --json` is bad usage.

A refusal reaches two readers. The first pane sketch showed the agent's
text ("src/registry.rs is claimed by t0045 … reply E212") to the user.
The CLI now writes both texts: `agent` (what happened, the next step,
that it is not the user's question) and `user` (one calm line).

**Either order with 0015:** if 0015 is done, the `agent` text is its
refusal and the `user` text follows its wording; if not, 0015 rewrites
both texts here, and keeps the user guard test passing.

**Later events use the same command:** 0042 (compaction re-inject,
sub-agent ceiling), 3731 (messages), 3719 (the floor before a `git
push`) and 0050 (Codex's usage window) add their events to `shuyi-crew
hook`, not hooks of their own.

## Nick input

None.

## Scope

**In:**
- **`shuyi-crew hook <harness> <event>`**, `<harness>` one of
  `claude-code`, `codex`, `grok-build`; `<event>` the harness's own
  event name (`PreToolUse`; `preToolUse`, `beforeShellExecution`):
  - Reads the hook JSON on stdin, capped at 8 MiB (2925 row 63, as 3731
    cites it). In a Crew repository, input it can't read or that passes
    the cap makes a refusing hook deny and a context hook add nothing.
  - Finds the root with `git rev-parse --show-toplevel` from the
    input's `cwd` (the process's folder when the input has none). With
    no `shuyi-crew.ron` there, or no root, it prints nothing and exits
    0 (`AGENTS.md`, rule 6), before reading anything else.
  - Prints only the harness's own shape. Claude Code and Codex:
    `hookSpecificOutput.permissionDecision: "deny"` with the reason,
    `additionalContext`, `decision: "block"`, and the `user` text as
    `systemMessage` where the harness shows it. Grok Build:
    `permission: "deny"`, `user_message`, `agent_message`,
    `additional_context`. Its output is valid JSON or empty, never
    anything else. It never answers `allow` or `ask`, and never prints
    `updatedPermissions` or `setMode`.
  - Where it can't do its own work in a Crew repository (an unreadable
    store, a failing `resources` command, git missing), it exits 0 and
    adds one line per session naming the checks that are off (3731's
    clause). The session is the input's `session_id`, recorded under
    `<git common dir>/shuyi-crew/hooks/`; when that can't be written,
    the line comes each time.
  - Reads the shell command from the input (`tool_input.command`;
    Grok Build's `command`) to tell a `git commit` or a `git push`:
    each segment split on `&&`, `||`, `;`, `|` and newlines, past env
    assignments and `git`'s `-C`/`-c` options. A push serves nothing
    yet (3719's).
  - An event or harness it doesn't know: exits 0 and prints nothing,
    with one line on stderr.
- **The claim rail**, its events in this ticket:
  - Before a commit (`PreToolUse` on `Bash`; Grok Build's
    `beforeShellExecution`): the work of `claim --staged`, run in
    process; a refusal denies the call. A command that also stages
    (`-a`, `--all`, a `git add` before it) has the tracked changed
    paths checked as below too.
  - On an edit (`Edit|Write|MultiEdit|NotebookEdit`; Codex's
    `apply_patch`, paths read from the patch's file headers; Grok
    Build's `preToolUse` `Write`): the work of `claim --check`; denies
    only what a claim would refuse.
- **`shuyi-crew claim --check <paths>... [--json]`**: writes no claim,
  uses no read id, takes no `--ack`, pushes and fetches nothing. It
  reads the claims this clone holds and the claim refs last fetched.
  Exit 0 when a claim would be granted, 1 when refused. Its JSON is
  `{"ok": bool, "refused": [{"resource", "holder", "exclusive"}],
  "agent": "…", "user": "…"}`. `claim --staged --json` gives the same
  shape.
- **`shuyi-crew harness --json`**: the whole matrix as JSON, and
  `harness <name> --json` one harness, so the plugin reads its own
  rows. `harnesses.ron`'s `cursor` row becomes `grok-build`, and
  `cursor` still names it.
- **`shuyi-crew studio install [--harness <name>]`**: prints the one
  install line per harness found on `PATH` (`claude plugin install
  shuyi-studio --marketplace ibasho-corp/shuyi-crew`, and Codex's and
  Grok Build's as their docs say on the day). It runs nothing.
- It sends nothing anywhere: no telemetry, no network call but git's
  own on the commit's claim.

**Out (do not do):**
- The plugin files and hook files: 0046, 0048, 0049.
- Other events: 0042's, 3731's, 3719's, 0050's.
- The refusal's final wording: 0015.
- A check after an edit: the game's own template hook runs them
  (engine#3486).
- Writes inside `Bash`: no hook sees them; the commit's claim and
  `land` are the backstop.

## Implementation steps

1. `claim --check` and `claim --staged --json` in `claim.rs`, with the
   two texts.
2. The hook module: stdin cap, root, the per-harness reader and writer,
   the shell command reader, the once-per-session line.
3. The claim rail's events.
4. `harness --json`, the `grok-build` row, `studio install`.
5. `docs/live-state.md` and `docs/charter.md` for `--check`; a
   `docs/studio-hooks.md` naming each event and its output.

## Acceptance criteria

- [ ] In a repository without `shuyi-crew.ron`, every harness and event
      prints nothing and exits 0, from input that is valid, malformed
      or past the cap.
- [ ] A hook run from a subfolder, or with `cwd` naming another
      worktree, finds that worktree's root.
- [ ] An edit of a path another live run holds exclusively is denied in
      each harness's shape; a free path gets no output.
- [ ] `git commit` with a staged path another run holds is denied;
      `git status` and `echo git commit` are not commits.
- [ ] `claim --check` leaves the journal, the claim store, the read ids
      and the refs on origin unchanged, refused or not.
- [ ] No `user` text matches an event id (`E\d+`), a read id (`R\d+`),
      a branch (`t\d{4}-`), a path separator or a hold code (each word
      the planner's `Hold` prints).
- [ ] No hook output, in any harness, holds `allow`, `ask`,
      `updatedPermissions` or `setMode`.
- [ ] With an unreadable store in a Crew repository, the hook exits 0
      and the failure line comes once per `session_id`.
- [ ] `studio install` runs no command and prints one line per harness
      on `PATH`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Golden: each harness's output for deny, context and the failure
  line, from each harness's documented input; every Grok Build output
  parses as JSON.
- Guard: the `user` text test above, over every refusal the CLI can
  write, so a new refusal joins it; the no-ron path over every harness
  and event word, so a new event joins it.
- Unit: the shell command reader; the cap at its edge; Codex's patch
  headers.
- Integration: a bare remote and two worktrees: `claim --check` and
  each rail event, refused and granted.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
