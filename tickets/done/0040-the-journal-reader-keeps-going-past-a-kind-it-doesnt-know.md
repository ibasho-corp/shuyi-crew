---
id: "0040"
title: "The journal reader keeps going past a kind it doesn't know, so an older shuyi-crew still works on a newer journal"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0040 — The journal reader keeps going past a kind it doesn't know, so an older shuyi-crew still works on a newer journal

## Context

Every worktree of a clone shares one journal (`docs/live-state.md`), and
two `shuyi-crew` builds can write it: Shuyi Engine pins a revision
(`shuyi-crew.rev`), and a person may run a newer one by hand. The
journal stays schema v1 while tickets add kinds to it (3704 added the
landing's, 3705 `charter-read`, `ack` and `compacted`). `Store::events`
parses every line into `Kind`, a closed enum, so one line of a kind a
build doesn't know makes the whole journal unreadable to it. Its
`claim --staged` (the pre-commit guard), `watch`, `journal finish` and
`push-main` then fail with a parse error, and no retry can recover: the
line is whole and valid. Found by review on 3705's PR.

## Nick input

None.

## Scope

**In:**
- `Kind` gains a catch-all for a kind this build doesn't know: the
  event is read, its id counts for the next one, and every reader
  passes over it (a replay, the sweep, `status`, the ack check).
- `journal` prints such a line as it was written, not as the catch-all.
- `docs/live-state.md` says the rule: a new kind keeps v1; a change to
  an existing kind's fields raises `v`, which a reader refuses by name.

**Out (do not do):**
- Builds released before this one: they stay unable to read a newer
  kind; this fixes it from here on.

## Implementation steps

1. The catch-all in `store.rs`, and the readers that match on `Kind`.
2. `journal`'s printing of an unknown line.
3. The docs and the tests.

## Acceptance criteria

- [x] A journal with a line of an unknown kind is read: `start`,
      `finish`, `claim --staged`, `watch --once`, `status` and the ack
      check work, and the next event's id counts past it.
- [x] `journal` prints the unknown line unchanged.
- [x] A line whose `v` isn't 1 is refused, naming its version.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the store reads a journal with a made-up kind between two
  known ones; a replay and the sweep pass over it.
- Integration: the commands above on such a journal.

## Completion notes

Done in 3705's PR (#28), not a PR of its own: Nick asked to fold it in
there, since that PR adds the first kinds a pinned build would trip on
(`charter-read`, `ack`, `compacted`).

- `Kind::Unknown` (`#[serde(other)]`) reads a line of any kind this
  build doesn't know; every reader already passes over a kind it doesn't
  match, `append` refuses to write one, and the next id counts past it.
- `Store::events` refuses a line whose `v` isn't 1, naming the line and
  its version; `journal` prints each line as written (`Store::lines`).
- `docs/live-state.md`, *Versions*: a new kind keeps v1, a change to a
  kind's fields raises `v`.
- Deviation: rule 1 (one ticket, one PR), at Nick's request.

Guard: the store's `a_kind_this_build_doesnt_know_is_read_and_passed_over`
and `a_line_of_another_version_is_refused_by_name`, and the CLI test
`every_command_keeps_working_past_a_kind_this_build_doesnt_know`
(`start`, `status`, `charter`, `claim`, `claim --staged`, `watch --once`,
`finish` and `journal` on a journal with a made-up kind).

Follow-ups: none. Builds released before this one still can't read a
newer kind; the engine's pin moves past this PR to get it.
