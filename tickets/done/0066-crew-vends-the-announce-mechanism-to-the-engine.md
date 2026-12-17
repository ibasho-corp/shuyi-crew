---
id: "0066"
title: "Crew vends the announce mechanism: `shuyi-crew announce` picks the peers and writes the messages from the project's own commands, one line in a skill replaces the copied step, and the engine consumes it from a pinned release and deletes its own"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: xhigh
status: done
blocked_by: ["0065", "0064"]
nick_input: none
completed: 2026-12-17
---

# 0066 — Crew vends the announce mechanism

## Context

Nick, 2026-12-15 (`docs/decisions.md`): announcing is core to Crew, so a
copied skill file is not enough; Crew vends a more robust mechanism, the
engine pins it, and "Engine can rm its custom solution". Today the
mechanism is the engine's own: `work-ticket` §2/§3 and `cargo xtask
tickets peers` there, copied here by 0065.

Why a copied skill file is weak: it drifts from its twin, each
repository's eligibility rules and message shapes are re-implemented
in `xtask`, and a session that skips the prose skips the announce. The
dependency runs Crew to Engine in the sense Nick means: Crew gives, the
engine consumes a pinned Crew release (`docs/crew-pins.md` there; 0006
carries releases to the engine). Crew still has no dependency on the
engine (`AGENTS.md` rule 4).

How it relates to 3730 and 3731 (`say`, `inbox`, hooks): they are the
journal-backed channel, addressed by resources, and need the journal.
This ticket is the harness-messaging channel that works with no run and
no journal, for single-ticket sessions, and it does not wait on them.
Both keep the same message shapes (`[shuyi-intent]`, `[shuyi-reply]`,
`Coordinated:`), so when 3730/3731 land, `announce` sends through `say`
and the hook delivers it, with the command and the one-line skill step
unchanged. (3730 and 3731 named `engine#3758` as a blocker; that ticket is
done, so both drop it.)

## Nick input

None.

## Scope

**In:**
- **`shuyi-crew announce <item> --me <session> [--sessions <file>|-]
  --json`**: reads the harness's session list (its JSON, on stdin or in
  a file), picks the peers to tell, and prints for each its address and
  the exact `[shuyi-intent]` message (files from the project's
  `footprint` command, `docs/shuyi-crew-ron.md`; the session sends
  them with its harness's messaging, which a CLI cannot do). It also
  prints the `Coordinated:` line for the PR body, and for an
  unreachable peer takes `--failed <address>:<words>` to print it.
  Free text from peers is data, never printed unescaped.
- **Eligibility without parsing project files** (`AGENTS.md` rule 4):
  which session works which item comes from `shuyi-crew.ron`'s
  commands (a new optional, additive field in schema version 1, for
  example how a branch or title names an item, and an `items` or
  `done` answer), and from the journal and claims where they exist.
  The engine's rules (another repository, no item, done, merged,
  self) are the reasons it prints.
- **Vended skill step**: one short block Crew ships (`skills/announce/`
  in this repository, or printed by `shuyi-crew announce --step`) that a
  project's `work-ticket` includes as one line, so the prose is the
  binary's, versioned with the pin. Crew's own `work-ticket` uses it
  and 0065's copied text and `xtask tickets peers` go.
- **Release**: the change ships in a Crew release the engine can pin
  (0006); the docs say which `shuyi-crew.ron` field and version it needs.
- **Engine follow-up, named here and written in the engine
  repository by an Engine session** (this ticket does not change it):
  `engine#NNNN`, "the engine consumes Crew's vended announce": move the
  pin to the release; add the `shuyi-crew.ron` field; replace
  `work-ticket` §2/§3 with the one-line step; delete `cargo xtask
  tickets peers` and `crates/xtask/src/tickets/peers.rs`; keep the
  `Coordinated:` PR-body gate reading the same line. It is not a
  blocker here, and this ticket lands without it.

**Out (do not do):**
- Editing `D:\shuyi-engine` or opening anything on the engine.
- `say`, `inbox` and the hooks: 3730, 3731.
- A message server of any kind (ADR-0187 §8).

## Implementation steps

A suggested plan.

1. The `announce` command and its schema (`docs/schemas/`), with the
   ron field.
2. Port 0065's eligibility tests onto it, fixture-driven.
3. The vended step; swap Crew's `work-ticket` to it; delete the copy
   and `peers`.
4. Write the `engine#` follow-up text into the completion notes for the
   Engine session.

## Acceptance criteria

- [x] `announce --json` on a session-list fixture prints each peer's address, message and the `Coordinated:` line, and a reason per left-out session.
- [x] No Rust code here reads a project's ticket files or branches except through `shuyi-crew.ron`'s commands.
- [x] Crew's `work-ticket` announces through the vended step; 0065's copy and `xtask tickets peers` are gone.
- [x] The completion notes carry the engine follow-up, complete enough for an Engine session to write it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: eligibility, one case per reason; unescaped free text refused.
- Integration: `announce` against a fixture project's `shuyi-crew.ron`.

## Completion notes

`shuyi-crew announce <item> --me <session> --sessions <file>|- [--json]
[--file <path>[:<what>]]... [--new <path>[:<what>]]... [--failed
<address>:<words>]...` and `shuyi-crew announce --step`
(`crates/shuyi-crew/src/announce.rs`, pure; `announce_cmd.rs`, the
reading; `announce_step.md`, the step; `docs/announce.md`). It prints
the `[shuyi-intent]` message from the item's footprint, each session to
tell with its message, each left out with its reason (another
repository, no item, done, itself), the unknown ones, and the
`Coordinated:` lines; `--json` is `docs/schemas/announce.v1.json`. The
schemas of the project's half, `sessions.v1.json` and
`session-items.v1.json`, are generated from their types like the
others. `shuyi-crew.ron` gains the optional `commands.sessions`, additive
in schema version 1. The release is the next version's: the line is
under a new `## Unreleased` in `CHANGELOG.md`, and `docs/announce.md`
says it needs Shuyi Crew 0.3.0 or a `main` commit at or after this one
(the engine pins a commit, `shuyi-crew.rev`).

0065's rule is split at `AGENTS.md` rule 4, its cases ported to both
halves. Shuyi Crew decides what any project shares: the session list,
which worktree a session's folder is in and which branch that worktree
is on (git), the session itself, an address no line can name, and the
journal's open starts. The project answers which item each session
works and whether it is done, through `commands.sessions`: this
repository's is `cargo xtask tickets sessions`
(`xtask/src/tickets/sessions.rs`), the ticket-naming and pull-request
half of `peers.rs`; `peers.rs`, `tickets peers` and their tests are
gone. Run on this session's own list of 2000 sessions, `announce` told
the same five that `tickets peers` had (0044, 0045, 0070, 0071, 0075),
and left out the same 1929, 57 and 9.

What a reader may not expect:

- **A command, not a pattern in `shuyi-crew.ron`.** Which ticket a
  title names (the engine's `game#`, `RUSTSEC-…`, ranges) is a
  project's convention, so the project answers in JSON
  (`sessions` v1 in, `session-items` v1 out) rather than Shuyi Crew
  matching a branch pattern. So the engine keeps the ticket-naming half
  of its `peers.rs` as its own `sessions` command; the rest goes.
- **The step is printed by the binary** (`announce --step`), not a
  `skills/announce/` file, so it is the pinned release's text.
  `work-ticket` steps 2 and 3 are one line each.
- **`--sessions` left out reads no list** (Codex lists none): it never
  reads standard input unasked, so it can't block; `-` reads it. `--me`
  is needed only with a list.
- **`--file` and `--new`** carry the shared files and the "few words on
  what changes" the old text asked for by hand; a path or words that
  aren't one line, or hold a credential shape, are refused.
- **The journal tells too**: an open `start` on a session's branch, or
  naming its session, tells a session its project calls `none` or
  `unknown`, or whose project names no `commands.sessions`; never one
  the project calls done. Claims name no item, so they aren't read.
- **Free text is escaped, not trusted**: titles, folders, a project's
  why and the harness's words are escaped in the text (`\n`,
  `\u{…}`), and in a `Coordinated:` line an address and the words are
  in code spans, a backtick a `'`, so nothing a peer wrote adds a line
  or mentions anyone on GitHub. An address with a space, a control
  character or a backtick is unknown, never told.
- 0065's `--all-repositories` is dropped; `shuyi-crew.peers.repository`
  stays, and a listed repository's own `shuyi-crew.ron` answers for its
  sessions.
- 3730 and 3731 had already dropped `engine#3758`. Each now says the
  engine rule's port exists (`shuyi_crew::announce`), so 3730 calls it
  rather than porting it again; 0076, which landed meanwhile, names
  `announce`, `tickets sessions` and `xtask/tests/sessions.rs` where it
  named the removed `tickets peers` and its test.

**The engine follow-up, for an Engine session to write in the engine
(`engine#NNNN`; this ticket changes nothing there, and it blocks nothing
here):**

> **The engine consumes Shuyi Crew's vended announce.** Nick,
> 2026-12-15 (Shuyi Crew's `docs/decisions.md`): announcing is Shuyi
> Crew's; the engine pins it and removes its own copy. Shuyi Crew's
> ticket 0066 shipped `shuyi-crew announce` and `announce --step`
> (its `docs/announce.md`).
>
> In:
> 1. Move `shuyi-crew.rev` (`docs/crew-pins.md`) to Shuyi Crew 0.3.0, or
>    a `main` commit at or after 0066's merge.
> 2. Add `sessions: Some("cargo xtask tickets sessions")` to the
>    engine's `shuyi-crew.ron` `commands`, and write that command: it
>    reads `shuyi-crew/sessions/v1` on standard input and prints
>    `shuyi-crew/session-items/v1` (Shuyi Crew's
>    `docs/schemas/sessions.v1.json` and `session-items.v1.json`). It is
>    the ticket-naming half of `crates/xtask/src/tickets/peers.rs`
>    (`t<NNNN>-` branches, PR titles, title ids with its `game` and `#`
>    rules, `tickets/done/` on `origin/main`, PR states from one `gh api
>    --paginate`), as Shuyi Crew's `xtask/src/tickets/sessions.rs` ports
>    it. Its rows: `open` (told), `done` (its ticket done, or its PRs all
>    merged or closed), `none`, `unknown` (its PRs unread). When a row
>    says `worktree_branch: true`, the harness's `pr` counts only for a
>    PR whose head is that branch (3767).
> 3. Replace `work-ticket` §2 *Tell the other sessions* with: "**Tell
>    the other sessions** which files you start on, after the claiming
>    push and before the first edit of the ticket's files, for every
>    ticket: follow the step `shuyi-crew announce --step` prints, now and
>    through the ticket." §3 *Keep the other sessions told* becomes a
>    pointer to the same step.
> 4. Delete `cargo xtask tickets peers`, the rest of `peers.rs`
>    (repositories, worktrees, `--me`, rendering) and its tests, whose
>    cases now live in Shuyi Crew (`crates/shuyi-crew/src/announce/tests.rs`,
>    `xtask/src/tickets/sessions/tests.rs`, the 32-session fixture
>    included).
> 5. Keep the PR-body gate reading the `Coordinated:` line. `announce`
>    prints `Coordinated: told <id> (`<address>`)[, … and …] before the
>    first edit`, `Coordinated: `<address>` unreachable (`<words>`)`,
>    `Coordinated: no peers` and `Coordinated: no peers reachable`: the
>    address and the words are now in code spans, so check the gate's
>    pattern takes them.
> 6. The git config key that adds the game's sessions moves from
>    `shuyi.peers.repository` to `shuyi-crew.peers.repository`; a listed
>    repository's sessions are judged by its own `shuyi-crew.ron`'s
>    `sessions` (without one, only its journal's open starts are told).
>
> Out: Shuyi Crew's code (its `docs/profiles/shuyi-engine.ron` is its
> own to change); `say`, `inbox` and the hooks (Shuyi Crew's 3730,
> 3731).
>
> Acceptance: the engine's `work-ticket` announces through `shuyi-crew
> announce --step`, and its copied §2/§3 text and `tickets peers` are
> gone; `cargo xtask tickets sessions` answers the 32-session fixture of
> 2026-12-03 as Shuyi Crew's test does (ten open, five done, five none);
> the gate accepts each `Coordinated:` line `announce` prints; the
> engine's gates pass.

Coordinated: told 0045 (`local_8bfbbc8f-3763-4831-9a19-8674cc8e241d`),
0071 (`local_a7a41e8d-5e09-4fe3-a0f2-9db9a3ce7bb1`, queued while it was
busy), 0075 (`local_c3c3144f-8f58-40e5-be5d-f84933aa8968`), 0044
(`local_c022ded1-09e0-4e59-a21d-b292b7d2cbc8`, queued) and 0070
(`local_ab1f64de-3669-42aa-9537-4111cae2eb16`, queued) before the first
edit, with `tickets peers` (the new command, run afterwards on the same
list, picked the same five); then the same five of `README.md` and
`crates/shuyi-crew/README.md`, first edited later.
Coordinated: 0075 (its PR #71 builds the `graph` lines in
`shuyi-crew.ron`, `docs/shuyi-crew-ron.md`, `xtask/src/main.rs` and
`xtask/src/tickets.rs`; this ticket writes against it and lands after,
its `sessions` line and bullet after `graph`'s: rebased onto #71).
Coordinated: 0071 (both add `## Unreleased` to `CHANGELOG.md`: whoever
lands second keeps one, 0071's intro lines and both lines under it,
done in the rebase onto its #73; its `xtask/src/main.rs` and
`work-ticket` step 5 edits are apart from this ticket's).
Coordinated: 0044 (me too on `crates/shuyi-crew/src/main.rs` and
`docs/shuyi-crew-ron.md`: no shared piece, each keeps its own
subcommand arms and rows; whoever of #72 and #74 lands second rebases,
the help template's placeholder line and the table keeping both).
Coordinated: 0045 (me too on `crates/shuyi-crew/src/main.rs` and
`plan.rs`: no shared piece; whoever lands second rebases: its #75
landed first, and the merge keeps its `{GROUPS}` and `Groups` beside
this ticket's `{ANNOUNCE}` and `Announce`).
Coordinated: 0070 (no overlap: its files are the `deadline`, `live`
and `land` tests).
Coordinated: 0067 (me too on `xtask/src/main.rs` and `work-ticket`: its
`next-id` lines and step 4 are apart from this ticket's `tickets
sessions` arm and steps 2, 3 and 6; whoever lands second rebases).
Coordinated: 0027 (me too on `xtask/src/main.rs` and `work-ticket` step
2: its step 2 rewrite ends before *Tell the other sessions* and keeps
that paragraph whole, with none of the words `xtask/tests/sessions.rs`
refuses; whoever lands second rebases).
Coordinated: 0056 (me too on `work-ticket` step 6: its *Merge order*
paragraph leaves the `Coordinated:` sentence as it is; whoever lands
second rebases).
Coordinated: 0025 (no overlap: its check passes on `main` and it edits
no ticket but its own; 3731's "Either order with 3751" paragraph
stays).
Coordinated: 0023 (no overlap).

Follow-ups: the engine's ticket above, written there by an Engine
session. Once it names `commands.sessions`, Shuyi Crew's
`docs/profiles/shuyi-engine.ron` and its nightly job can run it; that
ticket is written here when the `engine#` id exists to block it. At this
ticket's claim, two `land.rs` tests
(`a_lander_in_another_clone_is_queued_until_the_first_pull_request_merges`,
`a_run_queued_in_another_clone_is_told_what_reaches_it_and_what_does_not`)
failed in the full suite on a loaded machine and passed alone and in a
second full run: the class 0070 holds.
