---
id: "0046"
title: "Shuyi Studio for Claude Code: one plugin, `shuyi-studio`, whose settings hooks hold the claim rail and whose mod docks the studio pane beside the chat, as Nick signed it off"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0044", "0045"]
nick_input: sign-off
completed:
---

# 0046 — Shuyi Studio for Claude Code

## Context

Research: `docs/research/3721-harness-plugins.md`. Its recommendation
(§9) is Claude Code first, as one plugin that is both a set of settings
hooks and a mod. Under the mods guard a user's mod hooks on settings
events never run (§2), so the rails go in settings hooks and the mod
only draws. Nothing runs `claim --staged` today (§5): this plugin is
the claim rail's first real home. The design is
[`docs/studio-plugins.md`](../../docs/studio-plugins.md), and Nick
signed off the pane sketch `docs/research/3721-pane-sketches/pane-v4.html`
on 2026-12-15: "any more refinement can come after it ships" (§10).

0044 gives the one hook entry, `shuyi-crew hook <harness> <event>`,
with root discovery, fail-open, `claim --check --json` and the
refusal's two texts. 0045 gives the store-only snapshot, `shuyi-crew
status --pane --json`, with the groups the conductor named and their
counts. This ticket packages
both: it holds no logic and no state of its own (ADR-0187 §6).

- **Either order with 3751:** if 3751 is done, the needs-you card shows
  `questions --json`: the question, its options and what the answer
  frees; if not, 3751 adds the card to this pane.
- **Clips in the needs-you card (0046, 0047, 3751):** the card is this
  pane's, showing 3751's questions; the clips are 0047's. Whichever of
  0047 and 3751 lands second wires 0047's clips (both options in one
  animated `Svg`, in step, and "Full size" opening 0047's local player
  in the desktop app's built-in browser) into the card: if 0047 lands
  after the card exists, 0047 wires them; if 3751 adds the card after
  0047 landed, 3751 wires them in. If this ticket lands after both, it
  draws the card with them.
- **The talking thread** is the snapshot's `threads` (0045), which 3730
  fills (0045's clause); while it is empty, the map draws no thread.
- **Either order with 3730:** under the map, the pane draws one small
  button per open thread (an `Svg` takes no press). It opens the other
  run's session where the harness lets a mod do so, and otherwise puts
  `open the session of <run's group>` in the chat (checked on the day;
  the completion notes record which). If 3730 is done, the buttons come
  from the snapshot's `threads`; if not, 3730 asks this pane for
  nothing: the buttons appear when `threads` is non-empty.
- **Either order with 3731:** if 3731 is done, its message hooks are in
  `hooks/claude-code.json` already, each through `shuyi-crew hook`:
  keep them, and name the file in the manifest; if not, 3731 adds them
  to this plugin's hooks file in that form.
- **Either order with 3712:** the slider writes nothing itself: it puts
  "set the level to …" in the chat. If 3712 is done, the chat runs its
  `level`; if not, 3712 makes that sentence act.
- **Today's goal** is the snapshot's `goal` (0045), the course's title
  the conductor wrote in the user's words, which 3732's `course`
  records (0045's clause); while it is
  `null`, the pane shows the cap alone.
- **Either order with 0050:** if 0050 is done, the mod's refresh first
  passes `$.session.usage()`'s answer to `shuyi-crew usage record
  --harness claude-code`, and "automatic, up to N at once" says the
  snapshot cap's `why` when the window binds; if not, 0050 adds both.

**From 3732 (done):** the plugin's hooks file registers `Stop` on the
conductor's chat to `shuyi-crew stop-hook` (or 0044's `hook` form), in
the mod, never a project's tracked settings (ADR-0210). The command
acts only on the chat of the conductor that set the course, so the
registration needs no filter of its own.

## Nick input

**Sign-off:** Nick opens the built pane in his desktop app, beside a
fixture run, and compares it with `pane-v4.html`. He comments on what
differs; refinement beyond v4 is a new ticket.

## Scope

**Touches:** `studio/`, `.claude-plugin/marketplace.json`, `crates/shuyi-crew/harnesses.ron`, `docs/research/3721-harness-plugins.md`, `docs/studio-plugins.md`

**In:**
- **A spike first,** a throwaway mod never committed, in the desktop
  app's Code tab on Windows 11. It checks §4a's unverified cells: the
  rate an `isInteractive` `Svg` plays CSS and SMIL animation at
  (measured); whether raster frames (`<image>`, `data:`) draw in a pane
  `Svg`; whether a mod's `$.tool.call` reaches the built-in browser
  (`preview_start`, `show_pane`); whether a `127.0.0.1` page needs an
  approval; which codecs play; whether a mod can open another session.
  The results go in the completion notes and in the report's §4a, each
  cell made known or no, with its date.
- **The package in `studio/`:** `.claude-plugin/plugin.json` (name
  `shuyi-studio`, license `MIT OR Apache-2.0`, `engines.claude-code`
  pinned at the lowest version the spike passes on, `network: { hosts:
  [] }`); the repository's `.claude-plugin/marketplace.json`, source
  `./studio`; `hooks/claude-code.json`; the `conduct` skill; the mod
  module.
- **The settings hooks,** in `hooks/claude-code.json`, each
  `shuyi-crew hook claude-code <event>` in
  exec form, with a `timeout` of 5 s on an edit and 30 s on a commit
  (its claim is pushed): `PreToolUse` `Bash` whose command is `git
  commit` (`claim --staged`), and `PreToolUse`
  `Edit|Write|MultiEdit|NotebookEdit` (`claim --check`). They only deny
  or add context, in the CLI's words. A hook another ticket already
  wrote in the file (0042's, 3731's, 3719's) stays as it wrote it.
- **The mod,** as the design page's "The pane" says and `pane-v4.html`
  shows. `register` hooks only `session.start`, which checks for
  `shuyi-crew.ron` and only then opens the rest. Where the ron exists
  and `shuyi-crew` can't run (`shuyi-crew --version` through
  `$.process` fails, as when it isn't on `PATH`), the band says once
  which checks are off: a hook that can't start can't say it (0044).
  - The pane, opened by `/studio` or on its own when the window is wide
    enough: today's goal and the cap; the studio map (the goal at the
    hub ringed by one segment per piece, a room per group on a spoke,
    original pixel workers drawn once as `<symbol>`s, each state in its
    pose and colour, the talking thread, the legend of every emote, a
    pixel icon per room from a fixed set, taken in the rooms' order,
    never chosen from a group's name); under it, a button per open
    thread (the clause with 3730); the up-next bar and chips from
    the snapshot's `groups`, each its counts and the conductor's line;
    the level
    slider, four labelled, colour-coded stops and the line that says
    what the chosen one means.
  - The band above the prompt: one dot per piece in its state's colour,
    "N of M landed" and the "1 needs you" pill, on one line. It says
    when the plugin is older than the `shuyi-crew` it calls.
  - A toast when a question arrives.
  - A refused edit's row, through `ui.render` on `ToolUse`, drawn
    display-only with the CLI's user text, and that worker turned amber.
  - Refreshed by a `$.clock` timer every 5 s and by `turn.complete`,
    each calling `shuyi-crew status --pane --json`, never a project
    command.
  - The terminal: the band's dots, a line per group and the question as
    text. Mobile draws nothing.
- **Decisions and levels go through the chat.** A button that answers
  a question or changes the level, either of which would change the
  studio's state, puts the person's words in the chat
  (`$.prompt.submit` with `asUser`) and does nothing else. The viewing
  controls (pause, half speed, "Full size" opening the local player)
  change only what the person sees, and the thread buttons (above) only
  open a session or say so in the chat: none of them changes anything
  in the store. The mod calls no `$.http`, `$.telemetry` or `$.model`,
  answers only `deny`, and never answers `allow` or sets a mode: it
  sends nothing anywhere.
- `harnesses.ron`: the Claude Code `ToVerify` cells become `Known` with
  the dates and sources in the report's §3, but for the cells 0042
  writes (`RefuseSubagentSpawn`, `UnansweredPermissionPrompt`,
  `ReportsWaitingForInput`) and 0050 writes (`ReportsUsageOrRateLimit`):
  those stay as they are, or as those tickets wrote them. `studio/README.md` and the design page
  say what is built and how to install it.

**Out (do not do):**
- `shuyi-crew hook`, `claim --check` and the snapshot (0044, 0045);
  Codex (0048); Grok Build (0049).
- The compaction and sub-agent hooks (0042), the message hooks (3731),
  the floor hook (3719); a pane button that answers a floor question
  (3712's decision).
- A Claude artifact of a clip (it uploads, §4a); refinement beyond
  `pane-v4.html`; any hook in a project's tracked settings (ADR-0210).

## Implementation steps

1. The spike; record its results; pin `engines.claude-code`.
2. The manifest, the marketplace, the hooks file and the skill copy,
   with their tests.
3. The mod's gate and band, then the pane section by section against
   `pane-v4.html`, on a fixture snapshot.
4. The refused row, the toast, the terminal form.
5. `harnesses.ron`, the report's §4a, the docs; Nick's sign-off.

## Acceptance criteria

- [ ] The spike's results are in the completion notes and §4a, and
      `engines.claude-code` names the lowest version it passed on.
- [ ] `claude plugin validate --strict` passes; its `hooks:` line names
      no `tool.check` and no `PermissionRequest`, and its `calls:` line
      no `$.http`, `$.telemetry` or `$.model`.
- [ ] An edit of a path another live run holds is denied with the CLI's
      agent text, and its row shows the CLI's user text.
- [ ] A `git commit` whose staged paths would be refused is denied; one
      that passes records its claim.
- [ ] In a repository without `shuyi-crew.ron`, the plugin draws nothing,
      denies nothing and prints nothing.
- [ ] Every button that answers a question or changes the level puts
      words in the chat and changes nothing else; pause, half speed,
      "Full size" and the thread buttons change nothing in the store.
- [ ] A thread button opens the other run's session, or puts `open the
      session of <run's group>` in the chat, as the spike found.
- [ ] No string the pane draws holds a ticket id, a branch, a path or a
      hold code; a question that names a ticket is drawn with the
      ticket's title in its place (0051).
- [ ] Nick signs off the pane against `pane-v4.html`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- `claude plugin validate --strict` in CI, with the two lines above
  checked.
- `claude plugin test` over the terminal, desktop, VS Code and mobile
  surfaces with a fixture snapshot: what each draws, and that mobile
  draws nothing.
- The no-ron path: every hook and the mod, in a temporary repository.
- The string guard over every string the fixtures draw, and a fixture
  that would leak an id, to show it fails.
- The map `Svg` under 131,072 characters at the largest fixture (10
  workers, every state, every emote).
- The plugin's `conduct` skill equal to `.claude/skills/conduct/`.
- Each settings hook fed its documented input JSON; its output read.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
