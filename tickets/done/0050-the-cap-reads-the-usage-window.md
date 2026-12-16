---
id: "0050"
title: "The cap reads the harness's usage window where the harness reports it, so a run slows before the subscription's limit and the pane says why"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0050 — The cap reads the usage window

## Context

Research: docs/research/3721-harness-plugins.md (§6 item 11, §10 item 1).

The cap is already automatic. `run_cap` with no count is the machine's
fit (0003, 0007): 10 on Nick's machine, bound by memory. Nick,
2026-12-15: the user names a goal ("let's work on 3D rendering today"),
never a count. But the cap reads only cores, memory and disk. The
`conduct` skill's step 2 says to size the wave from the usage window
"where the harness reports it", and no code does. A run can spend the
week's usage in a morning and stop on the harness's refusal.

Where a harness reports the window (report §3, `ReportsUsageOrRateLimit`):

- **Claude Code**: a status line command's input carries `rate_limits`,
  with `five_hour` and `seven_day`, each a `used_percentage` and a
  `resets_at` (Pro and Max plans only); a mod reads it with
  `$.session.usage()`. A mod's `$.clock` timer still runs under the
  mods guard (report §2).
- **Codex**: `PostModelRequest` gives `token_usage`, and `/status`
  shows the limits to the user. Tokens alone are no window.

The conductor's chat runs `shuyi-crew plan` from its shell, which never
sees the status line's input. So the reading must be recorded where the
CLI finds it. The journal's `usage` event (3708) does not fit: it is one
finished session's spend, keyed to a start, not the account's window.

## Nick input

None.

## Scope

**In:**
- `shuyi-crew usage record --harness <name>`: reads the harness's JSON
  on stdin (64 KiB at most; more is refused), takes each window it
  finds, and writes the latest reading to `<git common
  dir>/shuyi-crew/usage-window.json` (`AGENTS.md`, rule 5), with the
  time it was recorded. Input with no window records nothing and exits
  0, so a hook that calls it never stalls. A harness format is read
  here, never a project's file (rule 4).
- Claude Code's form is read today: the status line input's
  `rate_limits`, and `$.session.usage()`'s answer, which the mod passes
  (both read if their shapes differ, checked on the day). Codex's is read only if its hook
  input carries a window's used percentage, checked against its docs on
  the day; if not, Codex records nothing and its cap is the machine's.
- A percentage is a whole number, rounded up, read from the JSON
  number's text without a float: its digits before the point, plus one
  if a nonzero digit follows. Clamped to 0..=100.
- A reading counts only before its window's `resets_at`. A reading at
  or over 100% stays in force until then, whatever its age. Any other
  reading counts while it is also under 30 minutes old. Otherwise there
  is none.
- The cap is the lowest of three: the machine's fit, the window's share,
  and `--agents <n>` when the user volunteered one. The window's share,
  for each window read, with `fit` the machine's fit and `u` the used
  percentage:
  - `u` under 50: no bound;
  - `u` from 50 to 99: `max(1, fit * (100 - u) / 50)`, rounded down;
  - `u` at 100: 0, until `resets_at`, however old the reading.
  The lower of the two windows binds, the weekly one on a tie. On a tie
  with the machine, the machine binds. Integers only (`u32`, `u64`); the
  planner (`shuyi-crew-plan`) is unchanged and still gets a `u32`.
- `Bound` gains `Usage(Window)`. `cap`, `plan` and `status` read the
  reading; each takes `--usage <file>` to read one directly instead.
- The bound in plain words, with no id, path or code: "slowing down:
  80% of this week's usage used, resets in 2 days"; at 0, "paused:
  this week's usage is used up, resets in 4h10m". `cap` prints it on
  its `cap:` line; `status --json`'s `cap` gains `usage` (each window's
  percentage, reset and age) and `why`, the plain line. The pane's
  "automatic, up to N at once" (0046) reads `why` from its snapshot
  (0045).
- `harnesses.ron`: Claude Code's `ReportsUsageOrRateLimit` cell becomes
  `Known`, naming the status line's `rate_limits` and the mod; Codex's
  as the check found it.
- The `conduct` skill stops asking for a count. Its description triggers
  on a goal ("let's work on X", "work on the ready tickets"), not "run
  N tickets at once"; its text drops "up to the user's agent count", and
  `--agents <n>` appears only as a count the user volunteered. Step 2
  says the cap already reads the window. Where the plugin ships a copy
  of the skill, both change.
- Docs: `docs/shuyi-crew-ron.md` (the cap), `docs/status.md` (its line
  on the usage window, which this ticket fills), `docs/live-state.md`
  (the store's file), `status.v1.json`.

**Out (do not do):**
- Who calls `usage record`. The plugin's mod calls it on its refresh
  timer (0046); Codex's hooks after a model request (0048), as
  `shuyi-crew hook codex PostModelRequest` (0044's command), which
  records the reading in process.
  **Either order with 0046:** if 0046 is done, add the call to its
  mod's refresh; if not, 0046 adds the call. **Either order with
  0048:** if 0048 is done and Codex reports a window, add the event to
  `shuyi-crew hook` and to its `hooks/codex.json`; if not, 0048 adds
  it.
- Sending the reading anywhere. It stays in the git common dir.
- Asking the user a budget question, or reading the user's own status
  line settings.
- Token counts as a window, or a guess at a plan's limits.

**Either order with 3732:** if 3732 is done, the count words are gone
from the `conduct` skill: keep its course wording and add only step 2's
line that the cap reads the window; if not, drop the count words here,
and 3732 rewords the skill for courses.

**Either order with 0045:** if 0045 is done, its pane snapshot's `cap`
gains `usage` and `why` too; if not, 0045 carries them there.

**Either order with 0042:** if 0042 is done, the usage window left in
`status`'s clock block reads this ticket's reading; if not, 0042 reads
it from here.

## Implementation steps

1. `cap.rs`: `Window`, `UsageReading`, the share and the new bound, as
   pure functions of integers, with the golden tables below.
2. `usage record`: the stdin reader per harness, the size limit, the
   percentage reader, the store file written whole (temporary file,
   then rename).
3. `cap`, `plan`, `status`: read the reading or `--usage`, the plain
   line, the JSON field and its schema.
4. `harnesses.ron`, the `conduct` skill, the docs.

## Acceptance criteria

- [x] With no reading, `cap`, `plan --json` and `status --json` print
      exactly what they print today (tested).
- [x] At a fit of 10, used 49, 50, 60, 80, 90, 99 and 100 give 10, 10,
      8, 4, 2, 1 and 0, with the plain line for each (tested).
- [x] A reading under 100% that is over 30 minutes old, or any reading
      past its `resets_at`, gives no bound. A 100% reading 31 minutes
      old with `resets_at` four hours away keeps the window's share at 0
      (tested).
- [x] `usage record` reads Claude Code's status line input, records
      nothing for input without `rate_limits`, and refuses input over
      64 KiB (tested).
- [x] No float in the new code; `79.2` reads as 80 (tested).
- [x] The `conduct` skill's description and text name no count the user
      must give (tested by a check on its `SKILL.md`).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit, `cap.rs`: golden cap tables over fit × five-hour × seven-day
  used percentages × `--agents`, each row's cap and bound; the ties.
- Unit, `cap.rs`: a reading's age against `resets_at`. A 60% reading 31
  minutes old gives no bound; a 100% reading 31 minutes old with
  `resets_at` four hours away keeps the window's share at 0; any
  reading past its `resets_at` gives no bound.
- Unit: the percentage reader over `0`, `49.0`, `79.2`, `100`, `100.5`
  and bad text.
- Integration (`tests/project.rs`): `usage record` from a fixture of
  Claude Code's input, then `cap` and `status --json` show the bound and
  its line; a stale fixture under 100% and no fixture keep today's
  output.
- The skill check: `SKILL.md`'s description holds no "N tickets" and
  its text no "agent count".

## Completion notes

The cap now reads the harness's usage window. `cap.rs` gains
`WindowKind`, `Window`, `UsageReading`, `Usage`, `window_share`,
`with_usage`, `why` and the float-free `percent` reader, with golden
tables over fit, both windows and `--agents`, the ties, and a reading's
age against its reset. `Bound` gains `Usage(Window)`; `Cap` gains
`usage`, the reading in force. `run_cap` is unchanged and `with_usage`
bounds its result, so every call without a reading gives what it gave.

`shuyi-crew usage record --harness claude-code|codex` (`usage.rs`, the
format, and `usage_cmd.rs`, the command) reads at most 64 KiB of stdin,
keeps the windows in `<git common dir>/shuyi-crew/usage-window.json`
(written beside, then renamed over), and keeps nothing for input with no
window. `cap`, `plan` and `status` take `--usage <file>`. `status
--json`'s `cap` gains `usage` and `why`, and its text a `usage` line.

Checked on the day (2026-12-15):

- Claude Code's status line docs: `rate_limits.five_hour` and
  `.seven_day`, each `used_percentage` (a number such as `41.2`) and
  `resets_at` in **epoch seconds**; on Pro, Max **and Ultra** (the
  ticket said Pro and Max), and only after the session's first response.
  `harnesses.ron`'s cell is `Known`.
- `$.session.usage()`: its answer's shape is in no doc the check could
  reach. `usage record` also reads the windows at the top of the JSON,
  in snake or camel case, `resets_at` as epoch seconds or an RFC 3339
  string, so the mod can pass it as is; 0046 checks its real shape when
  it adds the call, and adds a case here if it differs.
- Codex's hooks docs: `PostModelRequest` gives `token_usage` only, and
  no hook input carries a window. `usage record --harness codex` reads
  nothing, and `harnesses.ron`'s cell is `No`, naming why.

Deviations:

- `status`'s `cap.usage` and `cap.why` are outside the digest, like the
  clock: their reset and age move every minute, and a digest that moved
  with them would defeat `--since`. The cap number and its `bound` stay
  in the digest. `docs/status.md` and the schema say so.
- `status --json`'s test is in `tests/status.rs` (its fixture checks
  the answer against the schema), not `tests/project.rs`, which has the
  `usage record` and `cap` tests.
- A window whose `resets_at` is more than eight days away is skipped
  with a warning: a 100% reading with a reset in milliseconds would
  otherwise pause the run for ever.
- `why` is also printed, with a reading in force, when the machine or
  the user's count binds ("what this machine fits; its memory binds",
  "the count you gave"), so the pane always has a line; with no reading,
  it is absent.
- Either-order clauses: 3732, 0045, 0042, 0046 and 0048 are not done,
  so the count words are dropped from the `conduct` skill here (no
  plugin copy of it exists yet), and 0045 carries `usage` and `why` into
  its snapshot, 0042 reads the reading from here, 0046 adds the mod's
  call and 0048 has no window to add.

Follow-ups: none (0046 adds the mod's call and checks
`$.session.usage()`'s shape; 0045 and 0042 read what this ticket
records, each by its own either-order clause).
