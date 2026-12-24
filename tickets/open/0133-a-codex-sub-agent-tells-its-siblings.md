---
id: "0133"
title: "Parked: A Codex sub-agent tells the other runs of its course what it starts on: by Codex's own messaging if a sibling can be reached by the journaled handle, through the journal if not, and harnesses.ron says which"
type: feature
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: ["0048"]
nick_input: setup
completed:
---

# 0133 — A Codex sub-agent tells its siblings

> **Parked** (Nick, 2026-12-23, 0164): the Claude desktop app comes first,
> and it is Codex work only. Nobody starts it until Nick
> unparks it, which sets `status: todo` and a release's milestone and drops
> `Parked:` from the title.

## Context

0124 made a course's run find its peers in the journal: each other
open `start`, at the `session` handle the conductor journaled. For
sending, it checked one harness. On 2026-12-19 a Claude Code sub-agent
reached another sub-agent of the same chat with `SendMessage`, `to` the
raw handle (the Agent tool's `agentId`), so `announce_step.md` and the
worker's brief say to use it, and the journal fallback 0124's Scope
described was not built.

Codex was not checked: there was no Codex session, Codex isn't
installed on Nick's machine, and it needs his OpenAI sign-in. So for a
course conducted in Codex, nobody knows whether a worker can tell a
sibling anything. Today `announce_step.md` says, for Codex, to send
only to a session the user names (`codex queue --thread …`), which is
no path between the sub-agents of one chat. A Codex worker of a course
would find its peers (0124) and then record each as a refused send, or
`no peers reachable`: true, but the overlap 0124 was written to catch
(two workers editing one file, neither told) stays open in Codex.

This ticket checks it, and builds the fallback only if the check says
it is needed. Nothing in `harnesses.ron` records whether a harness's
sub-agent can message a sibling; 0124's finding for Claude Code lives
only in its completion notes and the step text. This ticket adds the
row, so the answer is data.

**Blocked by 0048** for three reasons: 0048 installs Shuyi Studio in
Codex and creates `studio/hooks/codex.json`, the only way the
fallback's one-line pointer reaches a Codex run before its next edit;
0048 rewrites Codex's cells in `harnesses.ron`, the lines this ticket
adds to; and 0048's re-read of Codex's docs on the day is the source
for its sub-agent tools.

**Either order with 3730 and 3731** (the journal's `say` and `inbox`,
and the hooks that deliver them; milestone "Engine: studio"): they are
the full message channel. If they are done when this starts and the
check finds no send between siblings, use `say` and its hook and build
nothing new. If not, the fallback here is the narrow one below, and
3730 later replaces it.

0097 (a worker as a desktop sub-session) changes Claude Code's workers
only, and nothing here.

## Nick input

**Setup:** Codex on this machine, signed in. If 0048's work already had
you do this, nothing more is needed.

1. In a terminal, run `node --version`. If it prints no version,
   install Node.js: `winget install OpenJS.NodeJS.LTS`, then open a new
   terminal.
2. Run `npm install -g @openai/codex`.
3. Run `codex login`, choose **Sign in with ChatGPT**, and sign in with
   your OpenAI account in the browser it opens. Do not paste an API
   key: a key is billed by usage.
4. Run `codex --version`. When it prints a version, tell the session
   "Codex is ready".

If the sign-in says the account has no plan that includes Codex, stop
there and say so: a plan is a separate decision, not part of this
ticket.

## Scope

**Touches:** `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/src/announce_step.md`, `crates/shuyi-crew/src/announce.rs`, `crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/announce.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/announce.md`, `docs/schemas/announce.v1.json`, `studio/skills/conduct/references/worker-brief.md`

**In:**
- **The check.** In a real Codex session on this machine, in a temp
  repository: a chat starts two sub-agents, journals each one's handle
  as the conduct skill says, and one sends a marked line to the other
  by that handle with Codex's own tools. Record what the conductor can
  journal as a Codex sub-agent's handle, the tool and the form of the
  address, and whether the line arrived (in the sibling's transcript),
  with the date and Codex's version.
- **The row.** A new row in `harness.rs`'s `Row`, "a sub-agent messages
  a sibling sub-agent of its chat", with a cell for every harness in
  `harnesses.ron`: Claude Code `Known` (`SendMessage`, `to` the Agent
  tool's `agentId`; 0124, 2026-12-19), Codex `Known` or `No` from the
  check with its date and version, Grok Build and bare MCP `ToVerify`.
- **If a Codex sub-agent reaches a sibling:** `announce_step.md`'s
  Codex sentence says how (the tool, the address as the journal holds
  it), beside the line for a session the user names. No fallback is
  built.
- **If it does not:** the journal fallback 0124 left out, for any
  harness whose cell in the new row is `No`:
  - `announce` writes each `tell` entry's `[shuyi-intent]` to the
    journal as an event addressed to the peer's item, and its
    `coordinated` line says the peer was told through the journal;
  - the peer's next `announce`, and its `shuyi-crew hook <harness>
    PreToolUse` output, say in one line that an intent waits and the
    command that prints it. The peer's text is never put in a hook's
    context (3731's rule), and a pointer is shown until the peer has
    read it, then not again;
  - the event is state under `refs/shuyi-crew/*` only (`AGENTS.md`
    rule 5), and in a repository without a `shuyi-crew.ron` the hook
    still prints nothing and exits 0 (rule 6);
  - `announce_step.md`, `docs/announce.md`, the schema (additive) and
    the worker's brief say so.
- The completion notes name which of the two was found and built.

**Out (do not do):**
- The journal's `say`, `reply`, `inbox` and their hooks: 3730, 3731.
- The fallback when the check finds Codex's own send works.
- Codex's plugin, its hooks file, its other `harnesses.ron` cells and
  the status line: 0048.
- Checking Grok Build or a bare MCP harness: their cells stay
  `ToVerify`.
- An API key, a paid plan, or anything billed by usage for the check.

## Implementation steps

1. Wait for Nick's "Codex is ready". Re-read Codex's docs and source on
   the day for its sub-agent tools (0048's notes name the version it
   read).
2. Run the check first: it decides everything after it, so no fallback
   code is written before its result is in the notes.
3. The row and its four cells, with `harness --json`'s tests.
4. The step text; then, only on a `No`, the fallback in `announce.rs`'s
   pure part, `announce_cmd.rs` and `hook.rs`, with tests, the docs and
   the schema.

**Estimated size:** small if Codex's own send works (a row, four cells,
a sentence); medium with the fallback.

## Acceptance criteria

- [ ] The completion notes give the check's result: Codex's version,
      the date, the handle a conductor can journal for a Codex
      sub-agent, the tool and address used, and whether the marked line
      reached the sibling.
- [ ] `shuyi-crew harness --json` shows the new row for all four
      harnesses: Claude Code and Codex each `Known` or `No` with a date
      and a source, neither `ToVerify` (a test).
- [ ] `announce_step.md`'s Codex text tells a course's run how its
      `tell` entries reach a sibling, and no longer leaves a sibling
      sub-agent with only `codex queue` to a session the user names (a
      test reads it).
- [ ] If the check found no send: in a temp repository with a course of
      two open starts on a harness whose cell is `No`, `announce <one>
      --json` records the intent for the other in the journal, the
      other's next `announce` and its `hook … PreToolUse` output each
      point at it in one line without its text, and after it is read
      neither does (tests).
- [ ] If the check found no send: with no `shuyi-crew.ron`, the hook
      prints nothing and exits 0 with an intent waiting elsewhere (a
      test).
- [ ] If the check found a send: no journal fallback is added, and the
      notes say so.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `harness.rs`: the new row is in `Row::ALL`, and every harness in
  `harnesses.ron` has its cell.
- A test that reads `announce_step.md`'s Codex text for the sibling
  path.
- Only with the fallback: unit tests in `announce.rs`'s pure part (an
  intent addressed to a peer's item, read once), integration tests in
  `tests/announce.rs` and golden hook I/O in `tests/hook.rs` through
  0044's harness, with and without a `shuyi-crew.ron`.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
