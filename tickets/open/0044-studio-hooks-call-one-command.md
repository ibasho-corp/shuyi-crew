---
id: "0044"
title: "`shuyi-crew hook` is the one command every Shuyi Studio hook calls: it finds the project, fails open, speaks each harness's JSON, and checks a claim without making one"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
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
(§5), so the plugin is its first. And `land` doesn't look at claims,
so with hooks off nothing stops a run landing a path another run holds
exclusively; `land` gets the check here. The rail also needs a check
that claims nothing: `claim <path> --ack` spent a read id even when
refused (observed in 3721), and `claim --staged --json` is bad usage.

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

**From 3732 (done):** `shuyi-crew stop-hook` is the conductor's `Stop`
hook (`docs/course.md`, *The loop doesn't end while anything is
ready*): it reads Claude Code's and Codex's hook JSON and fails open.
`hook` takes it in as its `Stop` case, keeping its record and its
guard, and the old name stays an alias until the mod's hooks file uses
the new one.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/src/harness_cmd.rs`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/studio.rs`, `crates/shuyi-crew/src/main.rs`, `docs/live-state.md`, `docs/charter.md`, `docs/land.md`, `docs/studio-hooks.md`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/land.rs`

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
    0 (`AGENTS.md`, rule 6), before reading anything else. When `git`
    can't run, it looks for `shuyi-crew.ron` in that folder and its
    parents itself: if it finds one, it gives the failure line below
    (the claim checks are off); if not, it prints nothing and exits 0.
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
    `<git common dir>/shuyi-crew/hooks/` (with git missing, it comes
    each time); when that can't be written, the line comes each time.
    The line covers a CLI that starts but can't work. A CLI that can't
    start (not on `PATH`) can't print it: that is the mod's or the
    harness's to report. In Claude Code the mod's `session.start` runs
    `shuyi-crew --version` and the band says which checks are off
    (0046); in Codex and Grok Build the harness reports a hook that
    fails to start (Codex in its TUI, Grok Build in its Hooks output
    channel).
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
    process, over every path the worktree would commit: staged,
    modified tracked, and untracked but not ignored (`git status
    --porcelain --untracked-files=all`). The hook runs before the whole
    command, so in `git add new.rs && git commit -m x` the new file
    isn't staged yet; the superset means a compound command can't slip
    it past. It also takes every path named to a `git add` in the same
    command, ignored or not, so `git add -f ignored.rs && git commit`
    is checked too (a forced add can stage an ignored file `git status`
    doesn't list). A refusal denies the call.
  - On an edit (`Edit|Write|MultiEdit|NotebookEdit`; Codex's
    `apply_patch`, paths read from the patch's file headers; Grok
    Build's `preToolUse` `Write`): the work of `claim --check`; denies
    only what a claim would refuse. On `unknown` it allows the edit and
    adds context saying the check couldn't be made and how old the last
    fetch is. It never denies offline work and never reports `unknown`
    as clear: the commit's claim and `land`'s check stay the ones that
    count.
- **`land` checks claims**, the rail that holds with every hook off (no
  hook, a Codex hook awaiting re-trust, a script that commits). Before
  it lands, `land` fetches the claim refs and runs the claim check on
  the branch's changed paths against `main`; a path whose exclusive
  resource another live run holds refuses the land, in the CLI's
  `agent` text, and nothing lands. When it can't fetch the claim refs,
  it refuses too, rather than land on stale ones. Today `land` doesn't
  look at claims.
- **`shuyi-crew claim --check <paths>... [--json]`**: writes no claim,
  uses no read id, takes no `--ack` and pushes nothing. It first
  fetches the claim refs (only `refs/shuyi-crew/claims/*`) from
  `origin` with a short timeout, then reads them and the claims this
  clone holds. Stale refs never grant: when it can't reach `origin`,
  it answers `unknown` with the age of its last fetch. Exit 0 when a
  claim would be granted, 1 when refused, 3 when unknown. Its JSON is
  `{"ok": bool, "unknown": bool, "last_fetch_secs": n|null,
  "refused": [{"resource", "holder", "exclusive"}], "agent": "…",
  "user": "…"}`, and `ok` is false when `unknown` is true. `claim
  --staged --json` gives the same shape.
- **`shuyi-crew harness --json`**: the whole matrix as JSON, and
  `harness <name> --json` one harness, so the plugin reads its own
  rows. `harnesses.ron`'s `cursor` row becomes `grok-build`, and
  `cursor` still names it.
- **`shuyi-crew studio install [--harness <name>]`**: prints the one
  install line per harness found on `PATH` (`claude plugin install
  shuyi-studio --marketplace ibasho-corp/shuyi-crew`, and Codex's and
  Grok Build's as their docs say on the day). It runs nothing.
- It sends nothing anywhere: no telemetry, no network call but git's
  own: the commit's claim, and the claim refs' fetch for `claim
  --check` and `land`.

**Out (do not do):**
- The plugin files and hook files: 0046, 0048, 0049.
- Other events: 0042's, 3731's, 3719's, 0050's.
- The refusal's final wording: 0015.
- A check after an edit: the game's own template hook runs them
  (engine#3486).
- An edit hook for writes inside `Bash`: no hook sees them; the
  commit's claim and `land`'s claim check (above) catch them.

## Implementation steps

1. `claim --check` (with its fetch of the claim refs and its `unknown`)
   and `claim --staged --json` in `claim.rs`, with the two texts.
2. `land`'s claim check in `land.rs`, before it lands.
3. The hook module: stdin cap, root (and the `shuyi-crew.ron` walk
   when `git` can't run), the per-harness reader and writer, the shell
   command reader, the once-per-session line.
4. The claim rail's events.
5. `harness --json`, the `grok-build` row, `studio install`.
6. `docs/live-state.md` and `docs/charter.md` for `--check`,
   `docs/land.md` for `land`'s claim check; a `docs/studio-hooks.md`
   naming each event and its output.

## Acceptance criteria

- [ ] In a repository without `shuyi-crew.ron`, every harness and event
      prints nothing and exits 0, from input that is valid, malformed
      or past the cap.
- [ ] A hook run from a subfolder, or with `cwd` naming another
      worktree, finds that worktree's root.
- [ ] An edit of a path another live run holds exclusively is denied in
      each harness's shape; a free path gets no output.
- [ ] `git commit` with a staged path another run holds is denied, and
      so are `git commit -a` over a held modified tracked path and `git
      add new.rs && git commit -m x` over a held untracked `new.rs`,
      and `git add -f ignored.rs && git commit -m x` over a held ignored
      `ignored.rs`;
      `git status` and `echo git commit` are not commits.
- [ ] `claim --check` leaves the journal, the claim store, the read ids
      and the refs on origin unchanged, refused or not.
- [ ] `claim --check` with `origin` unreachable answers `unknown` (exit
      3, `ok` false) with the last fetch's age; the edit hook then
      allows the edit with context saying the check couldn't be made.
- [ ] With every hook off, `land` of a branch that changed a path whose
      exclusive resource another live run holds is refused in the
      CLI's `agent` text, and `main` and origin are unchanged; a branch
      on free paths lands.
- [ ] With `git` not runnable, a hook in a folder under a
      `shuyi-crew.ron` gives the failure line, and one in a folder
      under none prints nothing; both exit 0.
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
  headers; the commit's path set (staged, modified tracked, untracked
  not ignored, and the paths a `git add` in the command names, a
  forced add of an ignored file included).
- Integration: a bare remote and two worktrees: `claim --check` and
  each rail event, refused and granted; `claim --check` with the remote
  gone (`unknown`); `land` refused on a held path with no hook run,
  including a claim made after the clone's last fetch; a hook with
  `git` off `PATH`, in and out of a Crew repository.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
