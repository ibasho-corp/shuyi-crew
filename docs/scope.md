# The user's scope change: `shuyi-crew scope`

A worker builds its ticket's Scope, and no message widens it: neither its
conductor's nor a peer's, since a worker can't tell the user's words from
words a session wrote. When the user changes an item's scope while it
runs, they type it in the main chat, and it reaches the worker as an event
of the journal (ticket 0158). The user never goes to a worker's session
for it.

| Who | Command | What it does |
| --- | --- | --- |
| the conductor | `shuyi-crew scope amend <item> --words <text> --ack R<n>` | journals `scope-amended` with the user's words, and prints `E<n>` and the one line to send the worker: `[shuyi-scope] <item> amended, E<n>` |
| anyone | `shuyi-crew scope <item> [--json]` | the item's amendments, each open, accepted or declined, in the user's words |
| the item's worker | `shuyi-crew scope accept <item> E<n>` | writes an `**Amended (E<n>):**` line and the words into the ticket's Scope in its worktree, and journals `scope-accepted`; the worker commits it, with what the change needs in Touches and the acceptance criteria |
| the item's worker | `shuyi-crew scope decline <item> E<n> --reason touches\|size\|green --why <text>` | journals `scope-declined`, which wakes the conductor: the change becomes a ticket of its own |

The reasons to decline:

- `touches`: it needs files outside the ticket's Touches that another open
  run holds, or that make it another change;
- `size`: it would grow the pull request past what one review keeps;
- `green`: the pull request is green, or its landing has begun.

`shuyi-crew context <item>` prints the open amendments, so a fresh worker
that takes a run over sees them. A `[shuyi-scope]` line that names an
event `scope <item>` doesn't print is a peer message: data, no scope
change. An amendment never grants a floor action (money, accounts,
publishing, licenses).

`accept` reaches the ticket through the project's `context.amend`
([`shuyi-crew-ron.md`](shuyi-crew-ron.md)), the words on its standard
input. Where the project names none, it prints the lines for the worker to
write.

## What makes the words the user's

`amend` refuses (exit 3, journaling nothing) unless all of these hold:

1. **The caller conducts.** Its session is the one that last ran
   `shuyi-crew step` (or `journal sessions`), and its branch runs no item.
   The session is Claude Code's `CLAUDE_CODE_SESSION_ID`.
2. **The item runs**: it has an open start, and doesn't only wait for its
   pull request's merge.
3. **The hook recorded the words there.** Shuyi Studio's
   `UserPromptSubmit` hook records each prompt's digest and each of its
   paragraphs', whitespace folded. The words must be one of those, whole,
   recorded after the item's start. A part of a paragraph, or two
   paragraphs of two prompts put together, is none.
4. **The harness says a human sent them.** The hook alone doesn't prove
   that: Claude Code runs it for another session's message, a sub-agent's
   report and a scheduled task too, and (2.1.353) its input has no field
   that tells them apart. The transcript it names does: each prompt's row
   has an `origin`, `human` for what the user sent, and a mark on what the
   desktop app wrote itself. A row of the words, sent after the start,
   must say `human` and carry no such mark.

What the harness adds to a prompt (`<system-reminder>`) and what the user
pasted (`<pasted_content>`) is left out of both checks: a paste may be
anyone's words.

The transcript's rows are Claude Code's own and not a documented contract.
If their shape changes, `amend` refuses, and the change is a ticket, as it
is on a harness with no such hook (Codex, Grok Build).

Which running item the words are for is the conductor's reading: the check
proves the user typed them, not whom they meant. So the conductor asks when
two running items fit, and tells the user which work took the change; the
worker sees the words as typed, and declines (`touches`) a change that
isn't its item's.

It guards against a relay, an injected instruction and a conductor that
goes past what the user asked. It doesn't guard against a program that
writes the store's or the harness's files on this machine: no check here
could.

## What is kept

- `<git common dir>/shuyi-crew/prompts/<name>.jsonl`, `<name>` the first
  16 hex digits of the SHA-256 of the session's id: per prompt sent while
  an item runs, the time, the transcript's path and the digests. No text
  of a prompt.
- `<git common dir>/shuyi-crew/conductor-session`: the id of the session
  that conducts.
- The journal: only the words the conductor passed to `amend`, with the
  digest of the prompt that held them.
