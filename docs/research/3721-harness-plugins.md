# 3721: harness plugins and mods that make the studio one pane

Research for ticket 3721, read on 2026-12-15. It answers what Claude
Code, Codex and Cursor let a plugin show, refuse and run, and decides how
each one carries Shuyi Studio. The shape it recommends is drafted in
[`docs/studio-plugins.md`](../studio-plugins.md).

How it was done: five readers worked in parallel. Four read one harness
each in its vendor's own docs, changelog and source. The fifth built
`shuyi-crew` at 27fdb82 and ran it in a throwaway repository, to list
what each surface and rail would call. The lead then fetched the pages
behind the claims the design rests on and checked them: the mods guard,
mods being on by default, Codex's hook trust, and Grok Build's
invalid-JSON rule. A cell marked *unverified* was not confirmed in a
vendor source on the day. It is a gap, not a guess.

## 1. What changed since ADR-0187 §6 (checked 2026-12-01)

- **Claude Code has mods.** A plugin can carry a TypeScript hooks
  module that draws a **pane docked beside the transcript**, a band
  above the prompt, buttons, selects, images and toasts, and that can
  refuse tool calls. Mods have been on by default since v2.1.286 in the
  desktop app and v2.1.287 in the terminal (2026-09-30 and 2026-10-01).
  They draw in the terminal, the desktop app's Code tab and the VS Code
  extension ([mods overview][cc-mods], "Where mods run"). This is the
  "fundamental shift" Nick asked for, and the tool for it now exists.
- **Codex has plugins** (since 0.110.0, 2026-03-05). A plugin bundles
  skills, MCP servers and hooks, and the hooks have been stable since
  0.124.0. Its terminal UI can show a **custom status line** fed by an
  MCP server. That is experimental in 0.177.4 and on by default on
  `main`. Its desktop app is now a view inside the ChatGPT desktop app
  (since 2026-07-09).
- **Cursor is now Grok Build** (2026-11-30). `cursor.com/docs` now
  redirects to `docs.grok.com/build`. It has three surfaces: the Agents
  Window (not built on VS Code), the classic editor (a VS Code fork) and
  the `grok` terminal UI. A Cursor plugin carries hooks, rules, skills
  and MCP, but **no UI**.
- The ADR's Codex cell "MCP elicitation only with a granular approval
  policy" is **wrong**. Under the default `on-request` policy an
  elicitation reaches the user. It is refused only under `never`, or
  under a granular policy with `mcp_elicitations = false`
  (`codex-rs/codex-mcp/src/elicitation.rs` at `rust-v0.177.4`).
- The ADR's Cursor cell "`preCompact` only observes" is **confirmed**.
  The cell "`preToolUse` with a `Write` matcher" is **confirmed** as a
  way to refuse an edit.

## 2. What each harness lets a plugin do

Versions read: Claude Code docs as of v2.1.345 (npm stable 2.1.345 on
2026-12-10, latest 2.1.347 on 2026-12-14). The `claude` on this
machine's PATH is 2.1.291 and the desktop app carries 2.1.345. Codex CLI
`rust-v0.177.4` (2026-12-12) and its `main` of 2026-12-15. Grok Build
desktop 3.34 (2026-12-10) and `grok` 2.0.13 (2026-12-05). VS Code 1.150
(2026-12-09).

| | Claude Code (CLI, desktop Code tab, VS Code ext.) | Codex (CLI, ChatGPT desktop, IDE ext.) | Cursor / Grok Build (Agents Window, editor, `grok`) |
| --- | --- | --- | --- |
| **Package** | `.claude-plugin/plugin.json`; skills, agents, commands, `hooks/hooks.json` (settings hooks under `hooks`, the mod under `modules`), MCP, output styles, `workflows/`, `monitors/` ([manifest][cc-manifest]) | root `plugin.json` (Agent Plugins format), `.codex-plugin/plugin.json` as fallback; skills, `mcp.json`, `hooks/hooks.json` ([plugins][cx-plugins]) | `.cursor-plugin/plugin.json`; rules, skills, agents, commands, `hooks/hooks.json`, `mcp.json` ([plugins][gb-plugins]) |
| **Beside the chat** | Mod `Pane` (docked, up to 45% width; inline above the prompt when the window is narrow), `AbovePrompt` band, `$.ui.status`, toasts, `Button`/`Select`/`Input`, `Image` (still PNG; terminal and desktop ≥2.1.337), `Svg`, `Markdown` ([mods interface][cc-mods-ui]). Settings `statusLine` command (terminal) | TUI: MCP status line, read-only, experimental in 0.177.4 ([create-statusline skill][cx-statusline]). Desktop: MCP Apps `thread`/`global`/`file` panels with buttons ([mcp-extensions spec][cx-ext]). IDE extension: **no plugins** | No plugin UI. MCP Apps render inline in the chat. Canvases are made by the agent only. The editor window can host a VS Code extension (Open VSX) with a status bar, tree views and webviews |
| **Refuse before it runs** | `PreToolUse` with `permissionDecision: "deny"` or exit 2; mod `tool.call` returns `{deny}`. Both fire for subagents' calls. Deny and ask rules hold whatever a hook allows ([hooks][cc-hooks], [permissions][cc-perm]) | `PreToolUse` on `apply_patch` (also matched as `Edit`/`Write`), `Bash`, MCP tools, `spawn_agent`; `permissionDecision: "deny"` or exit 2; `ask` is unsupported ([hooks][cx-hooks]) | `preToolUse` (matcher `Write`, `Shell`, `MCP:<tool>`), `beforeShellExecution`, `beforeMCPExecution`, `subagentStart`: `permission: "deny"` or exit 2 ([hooks][gb-hooks]) |
| **After an edit** | `PostToolUse` with `additionalContext`, or `decision: "block"` as feedback | `PostToolUse` with `decision: "block"` as feedback | `postToolUse` with `additional_context`; `afterFileEdit` has no output |
| **After a compaction** | `SessionStart` matcher `compact` with `additionalContext`; `PreCompact`, `PostCompact` | `SessionStart` source `compact` with `additionalContext`; `PreCompact`, `PostCompact` | `preCompact` **only observes**; `sessionStart` is fire-and-forget. Re-inject at the next `postToolUse` |
| **Veto of done** | `Stop`, `SubagentStop` (`decision: "block"`, at most 8 in a row). `TaskCompleted` rarely fires on current models since 2.1.268 | `Stop`, `SubagentStop` (`decision: "block"` + reason) | `stop`, `subagentStop` (`followup_message`, `loop_limit` 5) |
| **Questions** | `AskUserQuestion`; MCP elicitation; mod `$.ui.ask` and pane buttons | MCP elicitation (form, `oneOf` choices on desktop); `request_user_input` only in Plan mode | MCP elicitation (enum detail *unverified*); the `AskQuestion` card is not documented, depends on the model, and a plugin can't trigger it |
| **On a timer or event** | Mod `$.clock.every`; plugin `monitors`; `/loop` and cron (session-scoped); desktop and cloud scheduled tasks | `notify` (turn complete), async hooks; desktop automations; `codex queue --thread` puts a message into a running session | Cloud automations only; locally, hook events, plus extension activation and file watchers in the editor |
| **Messages between sessions** | Mod `$.session.send` / `session.receive`; `SendMessage` | `codex queue` (0.149.0+) | `grok` 2.0.5: agents message each other (Agents Window *unverified*) |
| **Install** | `claude plugin marketplace add owner/repo`, then `claude plugin install name@mkt`; desktop: + → Plugins. Auto-update is **off** for third-party marketplaces ([install][cc-install]) | `codex plugin marketplace add owner/repo`, `codex plugin add name@mkt`. Reads `.claude-plugin/marketplace.json` too. Git marketplaces auto-upgrade | Public marketplace (open source, every update reviewed by hand), or a team marketplace; local `~/.cursor/plugins/local/` |
| **Switched off by** | `disableAllHooks`, `--bare`, `--safe-mode`, managed `allowManagedHooksOnly`/`allowManagedModsOnly`, an untrusted folder | `[features] hooks = false`, per-hook disable, managed only. **A hook runs only once the user trusts it, and trust is per content hash: every update asks again** ([hooks][cx-hooks], "Review and trust hooks") | Settings, enterprise MDM; project hooks in `grok` need `/hooks-trust` |
| **License, terms** | Claude Code is proprietary ("© Anthropic PBC. All rights reserved", `LICENSE.md`). A plugin is our own code under our license. A self-hosted marketplace needs no submission ([publish][cc-publish]) | Codex CLI is Apache-2.0. The public directory **refuses plugins with hooks**, so we ship through our own marketplace ([submission][cx-submit]) | Anysphere ToS (2026-09-03) treats plugins as third-party services. Use Open VSX, never Microsoft's marketplace, whose terms limit use to Microsoft's products ([marketplace ToU][ms-tou]) |

**The mods guard.** On a machine with managed settings or
`managed-mcp.json`, or under a Team or Enterprise `/login`, Claude Code
loads a built-in guard. Under it, a user-installed mod's hooks on
`classic.*` (the settings events), `prompt.compose`, `prompt.section`,
`session.compact` and similar **never run**
([mods admin][cc-mods-admin], "Know which hooks of a user's mod don't
run"). `tool.call`, `ui.render`, commands and timers still run, and so
do the plugin's settings hooks in `hooks/hooks.json`. So the rails go
in settings hooks, and the mod draws.

**A mod is not sandboxed.** It runs as the user; `$.process`, `$.fs`
and `$.http` need no prompt ([mods admin][cc-mods-admin]). A mod can
also *loosen* permissions (`tool.check` answering `allow`, a
`PermissionRequest` carrying `setMode`). Shuyi Studio answers only
`deny` and never loosens anything. Its build ticket checks this with
`claude plugin validate`, whose `hooks:` line must name no `tool.check`
and no `PermissionRequest`.

## 3. The ADR-0187 §6 matrix, re-checked

| Row | Claude Code | Codex | Cursor / Grok Build |
| --- | --- | --- | --- |
| Parallel workers | holds; `isolation: worktree`; agent view (`claude agents`) | holds: subagents have no worktree each, but Command Center sessions get one (0.156.0) | holds; worktree or cloud-VM isolation per subagent |
| Waves as a script | holds; **a plugin can ship `workflows/*.js`** | still none in the chat; `codex queue` from outside | `grok` only (`.grok/workflows/*.js`, JS since 2.0.5); none in the editor or the Agents Window |
| Rehydrate after compaction | holds (classic hook; the mod's own path is passed over under the guard) | holds | **confirmed: can't inject**; re-inject at the next `postToolUse` |
| Claim on write | holds; `PreToolUse` input carries `agent_id` in a subagent | holds; writes through `Bash` are not seen | **known**: `preToolUse` matcher `Write`; the path's field in `tool_input` is *unverified* |
| Veto of done | `Stop`/`SubagentStop`; drop `TaskCompleted` | holds | holds |
| Structured questions | holds; plus `$.ui.ask` and pane buttons | **corrected**: elicitation reaches the user under `on-request` | elicitation listed; multiple choice *unverified* |

`harnesses.ron`'s `ToVerify` cells, as read today (the build tickets
write them):

| Row | Claude Code | Codex | Grok Build |
| --- | --- | --- | --- |
| RefuseSubagentSpawn | Known: `PreToolUse` on `Agent` deny; mod `agent.spawn` `{deny}` | Known: `PreToolUse` on `spawn_agent` | Known: `subagentStart` deny |
| ReportsUsageOrRateLimit | Known: `statusLine` input `rate_limits` (Pro/Max only), `$.session.usage()` | Known: `PostModelRequest` `token_usage`, `/status` | partly: in-app only |
| UnansweredPermissionPrompt | Known: it **pauses**; the prompt surfaces in the main session | Known: unattended, the action **fails** back to the parent | *unverified* |
| ReportsWaitingForInput | Known for sessions: `claude agents --json` `waitingFor` | Known on desktop (Activity view) | *unverified* |
| ListAndStopSessions | Known: `claude agents --json`, `claude stop <id>` (agent view is a research preview) | Known: `/subagents`, `/agents` | `grok`: `/workflow runs`/`stop`; editor *unverified* |

## 4. The studio's surfaces, per harness

What each surface reads and runs comes from Shuyi Crew's CLI as it
stands at 27fdb82, and from the open tickets that add the rest.

| Surface | Data (today or ticket) | Claude Code | Codex | Grok Build |
| --- | --- | --- | --- | --- |
| Status | `status --json` (3705, today) | mod pane section and band row | TUI status line (MCP); desktop thread panel | `postToolUse` context only; editor: an extension's status bar (not planned) |
| Question inbox, with answer buttons | `questions --json`, `answer` (3751, 3712) | pane list of `Button`s | elicitation form, one question at a time; desktop panel | MCP elicitation or an MCP App inline |
| Clips and side-by-side | engine `shuyi clip`/`compare` (engine#3713, done); no command in `shuyi-crew.ron` names one yet | a flipbook of the clip's frames, side by side (§4a) | desktop `file`/`thread` panel (HTML, so a `<video>`); none in the TUI | MCP App inline (HTML) |
| Waves, and why each waits | `plan --json` (3701, today; next wave of ready items only) | pane section; `Svg` in the desktop app and VS Code, text in the terminal | status-line summary; desktop panel | MCP App |
| Control level switch | `level` (3712), `mode` (3732) | `Select` | MCP tool | MCP tool |
| Messages between sessions, with buttons | `inbox --json`, `reply` (3730); push (3731) | pane section, reply buttons; push by `$.session.send` | `codex queue` delivers; elicitation answers | `grok` messaging; editor *unverified* |

**The engine's repository.** The same surfaces work there, with engine
tickets in place of a game's items. Status and waves work today on the
engine profile. Questions come from engine tickets with `nick_input`
(3732, 3751). There is no level switch, because the engine's profile is
fixed. Messages are covered by 3730 and 3731. The engine's tracked
hooks never run Shuyi Crew (ADR-0210), so in the engine **the mod's
hooks are the only early delivery and the only commit guard**.

### 4a. Clips at full frame rate (Nick asked, 2026-12-15)

A Claude Code mod has **no video element**: no `<video>`, no iframe and
no web view. Nick asked for more than the 10 frames a second of a
swapped `Image`, and why Claude's artifact support isn't used. From the
types of build 2.1.345 (`types/claude-code.d.ts`), the vendor's mods
pages and the artifacts server's own guide:

| Way | Rate | Where | Leaves the machine | Status |
| --- | --- | --- | --- | --- |
| **An animated `Svg` in the pane.** Both options in one `Svg` with `isInteractive`, drawn as vector or pixel shapes and moved by CSS keyframes or SMIL on one timeline, so they stay in step | the screen's rate (about 60) | desktop; VS Code (no hover there); terminal: none (`Svg` isn't on its table) | no | known: "SMIL animation … work" in the sandboxed frame (`SvgProps.isInteractive`); 131,072 characters at most. Raster frames inside it (`<image>`, `data:`) are refused for a Backdrop and *unverified* for a pane |
| **A local player page, "Full size".** `shuyi-crew` serves a page with a `<video>` (WebM, one A\|B video or two on one clock) on `http://127.0.0.1:<port>/<token>`; a pane button opens it in the desktop app's built-in browser, beside the chat (`$.tool.call` of `preview_start`, then `show_pane`) | the video's rate | desktop app | no | *unverified*: that a mod's `$.tool.call` reaches the app's browser tools, that a localhost page needs no approval, and which codecs play |
| The same page as a pane `Link` | the video's rate | desktop and VS Code draw `http://localhost` and `https:` links live; a `file:` link draws as plain text | no | known for the drawing ([mods interface][cc-mods-ui]); where a click lands is *unverified* |
| A swapped `Image` (flipbook) | 10 a second on the desktop ("a redraw: ten a second at most"); about 60 by `$.ui.blit` in kitty, Ghostty, iTerm2 | desktop, those terminals | no | known; Windows Terminal, VS Code and mobile show the `alt` |
| **A Claude artifact** with a `<video>` | the video's rate | the app's artifact pane, claude.ai, phone | **yes: publishing uploads the clip to claude.ai** | known: the artifacts guide (`pages`); an artifact can't be embedded in a mod's pane |

**The plan.** In the pane, the question card plays both options as one
animated `Svg`. The project's clip command, named in `shuyi-crew.ron`,
gives each option as vector keyframes or a short sprite strip; Shuyi
Crew passes it along and parses nothing (`AGENTS.md`, rule 4). "Full
size" opens the real video in the built-in browser from a page this
machine serves. An artifact is never made by default: it uploads, which
is the floor, so it would only be a "share to my phone" step the person
says yes to each time. The Claude Code build ticket's first step is a
throwaway mod that checks the three *unverified* cells and measures the
rates.

**The spike (ticket 0046, 2026-12-17).** A throwaway mod in the desktop
app's Code tab on Windows 11, Claude Code 2.1.345 (built 2026-12-10),
app 19.9903.1 (Chromium 156), never committed. What it found, each cell
made known or no:

| Cell | Found | How |
| --- | --- | --- |
| A mod's `$.tool.call` reaches the built-in browser | **known, yes**: `mcp__Claude_Browser__preview_start` opened `http://127.0.0.1:8765/` and answered `navOk: true`; `mcp__ccd_view__show_pane` answered (it moves nothing while the session isn't on screen) | the mod's `session.start`, `$.tool.list()` and `$.tool.call` |
| A `127.0.0.1` page needs an approval | **known, no**: the page opened with no prompt, from a mod's call | the same call; the server's log shows the page's request |
| Which codecs play | **known**: WebM VP8, VP9 and AV1, MP4 H.264, HEVC and AV1 answer `probably`; Ogg Theora `no` | `canPlayType` in that page |
| A mod can open another session | **known, yes, by id**: `mcp__ccd_window__open_session_in` is on a mod's `$.tool.list()` and answers its call (its rules: `split` for another session, which the app may ask the user about first) | the mod's call; the snapshot names runs, not sessions, so the pane's thread button puts `open the session of <group>` in the chat |
| `shuyi-crew` not on `PATH` | **known**: `$.process.run` rejects with `ENOENT` | the mod's `session.start` |
| The rate an `isInteractive` `Svg` plays CSS and SMIL at | **known: the screen's rate**, 240 a second on this machine's display; a linear CSS move, a SMIL move and a 240-step CSS move all ran smooth in the pane, with a rare micro-stutter under load | the frame is script-less, so the rate was measured with `requestAnimationFrame` in the same app's Chromium (240.3 over 3 s), and the pane's three moves were watched on screen (Nick) |
| Raster frames (`<image>`, `data:`) in a pane `Svg` | **known: no in an `isInteractive` `Svg`, yes in a still one.** A `data:` PNG draws in a still pane `Svg` and not in an interactive one; in the app's browser a script-less sandboxed frame draws it, so it is the pane's own frame that refuses it | the spike's pane, on screen (Nick) |
| How a pane `Svg` is sized | **known**: an interactive `Svg` whose markup says `width="100%"` (or any width past the pane's) spans the pane and follows a resize at once; one given a `width` prop follows it a beat late. Its frame is as tall as its `height` prop, else a default the drawing shrinks into, so each needs one. A still `Svg` grows to the pane's width unless given a `width` prop, which it keeps. A pane column is about 7.5 CSS pixels (83 columns, about 630 pixels) | labelled bars and a ruler in the spike's pane, watched on screen while the pane was resized (Nick) |

So a clip's frames in the pane are vector shapes moved by CSS or SMIL
(the plan above), never raster frames in an interactive `Svg`; a still
picture may be a raster in a still `Svg`.

**Mobile draws nothing.** No mod pane or band draws on mobile, and under
Remote Control from a phone the mod draws only in the host's terminal
([mods overview][cc-mods]). The fallback there is the session's own
text.

## 5. The rails, per harness

ADR-0187 §6 says each rail already holds without a hook, in the CLI or
a git hook. Running the CLI found that this holds for two rails only:

- **The charter refusal holds in the CLI today.** `land`, `claim
  <path>` and `problem` refuse without `--ack R<n>`. With `--json` the
  refusal is one JSON line (`{"error":"ack-refused","cause":…}`, exit 1).
  A pre-tool hook here would add almost nothing, because the refusal
  comes in the same tool call. The useful hook is the compaction one
  (0042), which re-injects `status` so the next call has a fresh read.
- **The floor holds for `push-main` only** (3704). Nothing else in the
  CLI is a floor action, and a hook may not invent floor rules of its
  own. Publishing, money, accounts and licenses stay with the harness's
  permission mode, which stays the user's.
- **Claims hold only on paper.** Nothing runs `claim --staged` today:
  the engine forbids a tracked hook that runs Shuyi Crew (ADR-0210), the
  game template's claim hook was cut (3719), and the worker brief never
  claims. 3703's follow-up names "the mod's hook that runs `claim
  --staged`" as 3721's. **The plugin is therefore the claim rail's first
  real home, not an earlier copy of it.**
- **Message concerns** hold only where something runs `claim --staged`,
  which is nothing today (3730, 3731).
- **Checks after an edit** have no per-edit command in Shuyi Crew. A
  game's own template hook runs them (engine#3486, in the game's
  tracked `.claude/settings.json`; Grok Build reads that file too). The
  plugin adds no second check: that would run the checks twice and be
  a rule of its own.

| Rail | Claude Code | Codex | Grok Build |
| --- | --- | --- | --- |
| Claims, before a commit | `PreToolUse` on `Bash` matching `git commit` → `claim --staged`; deny on refusal | same, on `Bash` | `beforeShellExecution` matching `git commit` |
| Claims, on an edit | `PreToolUse` on `Edit\|Write\|MultiEdit\|NotebookEdit` → a dry-run check; deny only when the claim would be refused | `PreToolUse` on `apply_patch` | `preToolUse` matcher `Write` |
| Charter, after a compaction | `SessionStart` `compact` → `journal --compacted`, `status` (0042) | same | `preCompact` records; the next `postToolUse` re-injects |
| Floor (`push-main`) | `PreToolUse` on `Bash` matching `git push` → the floor query (3719) | same | `beforeShellExecution` |
| Messages | 3731's hooks | 3731's Codex form | Grok Build form, after 3731 |
| Sub-agent ceiling | `PreToolUse` on `Agent` (0042) | `PreToolUse` on `spawn_agent` | `subagentStart` |

Writes made inside `Bash` escape every harness's edit hook, and the
pre-commit claim holds only where its hook runs. `land` does not look
at claims today (`land.rs` names them only in a test). So with hooks
off, a Codex hook awaiting re-trust, or a `Bash` write committed by a
command the hook doesn't read as `git commit` (a script that commits),
nothing stops a run committing and landing a resource another run
holds exclusively. The independent guard comes with 0044: `land` runs
the same claim check on the branch's changed paths before it lands,
and refuses a path whose exclusive resource another live run holds.

## 6. What the CLI lacks for the plugin

The plugin must hold no logic (ADR-0187 §6). Running the CLI found
pieces a hook or pane needs that no ticket plans yet:

1. **One hook entry.** There is no `shuyi-crew hook`. Each harness has
   its own stdin and stdout JSON (Claude Code and Codex share theirs;
   Grok Build's is `permission`/`user_message`, and its permission
   hooks **block on malformed JSON even with exit 0**). The CLI also
   reads `shuyi-crew.ron` only from the current folder, so every hook
   must find the project's root first. That is one place for the
   harness's I/O, root discovery, the fail-open rule and its one failure
   line per session (3731's clause), and an input size cap (2925 row 63):
   **new ticket**.
2. **A cheap snapshot for the pane.** `status --since` still re-runs
   every project command: about 205 ms with `echo` commands, and in the
   engine each one is `cargo xtask` (not measured). A pane polled every
   few seconds needs one store-only answer (journal, claims, problems,
   unread mail, waiting questions, with a digest): **new ticket**.
3. **A claim check that claims nothing.** `claim <path> --ack` used a
   read id even when the holder refused it (observed), and the holder
   refusal is text only (`claim --staged --json` is bad usage). A hook
   needs `claim --check <paths> --json`: no claim, no ack used, nothing
   pushed. It fetches the claim refs first and answers `unknown` when
   it can't, so stale refs never grant. Part of the hook ticket (1).
4. **The whole graph.** `items` lists ready items only, so later waves
   and blocked items are invisible. This belongs with 3732's course.
5. **A clip in a question.** No `shuyi-crew.ron` command names
   `shuyi clip`, and no question format holds a clip. This belongs with
   3710 and 3712.
6. **Who presses a pane button.** `answer`, `level` and `mode` take
   `--ack R<n>`, and a pane reads no charter. A floor answer needs a
   `via` an agent can't forge (3712's open decision, whose option 1 is
   "a button in Shuyi Studio's inbox, once its build shows an agent
   can't press it"). **The finding:** a mod runs as the same user as
   the agent's `Bash`, so a CLI call from the mod and one from the agent
   look the same to the CLI. No mod API gives a secret the agent's tools
   can't read, unless the user's sandbox keeps `Bash` out of the mod's
   store. So the pane's buttons **put the person's answer into the chat
   as their own words** (`$.prompt.submit` with `asUser`). The chat holds
   the read id and runs `answer`, which records `via: conductor-chat`.
   A floor answer from the pane waits on 3712's decision. This belongs
   with 3712.
7. **`level` writes the tracked `shuyi-crew.ron`.** A pane switch would
   dirty a checkout, and no ticket says on which branch it commits.
   3712.
8. **A user's reply in the messages pane has no actor** ("a run speaks
   only for itself", 3730). The pane opens the session instead of
   replying for it. 3730.
9. **`harness --json`**, so the plugin reads its own matrix rows. Part
   of the hook ticket.
10. **A phrase becomes a course** (§10 item 1). 3732's goal is a
    milestone, ids or a ticket; 3737 sends every phrase to a plan step
    that writes new tickets, even when tickets for it exist. Matching
    the phrase is the conductor's judgment, not code's: it reads the
    open tickets, passes the ids of those that belong to the goal with a
    short title in the user's words, and only what no ticket covers
    goes to 3737. What is missing is `course` recording that title, and
    the `conduct` skill's wording that makes a count look required.
    This belongs with 3732.
11. **A cap that reads the usage window.** The cap reads cores, memory
    and disk, never the subscription's window, even where the harness
    reports it (Claude Code's `statusLine` `rate_limits`, a mod's
    `$.session.usage()`): **new ticket**.
12. **Groups and their lines.** The pane's "up next" counts the next
    work in groups ("2 shadow pieces · after your answer"). Grouping is
    the conductor's judgment: it names a few groups when it starts a
    course, puts each item in one, and writes a plain line for a group
    or a waiting item. Nothing records those choices, so neither the
    pane nor a compacted chat can read them back. The CLI records them
    and counts per group; it infers no group (no area field, no change
    to the items contract, nothing from milestones). Part of the
    snapshot ticket.
13. **Two texts for a refusal** (§10 item 6): the claim refusal's agent
    and user texts. The CLI writes both (0015 owns the refusal's
    wording); the hook ticket carries them through `claim --check
    --json`.

## 7. One source, several harnesses

- **One folder, `studio/`, is the package for all three.** Skills
  (`SKILL.md`) load in Claude Code, Codex and Grok Build alike. Codex
  reads `.claude-plugin/marketplace.json`, and `grok` reads Claude Code
  plugins and marketplaces. Each harness gets its own manifest and its
  own hooks file, named in that manifest (`hooks/claude-code.json`,
  `hooks/codex.json`, `hooks/grok-build.json`), so no harness reads
  another's format. The Claude Code mod module is Claude Code's only.
  Whether one folder loads cleanly in all three is checked by each build
  ticket on its day. If one doesn't, that harness gets a subfolder.
- **Every hook calls the same command,** `shuyi-crew hook <harness>
  <event>`, so the logic is written once, in the CLI, with tests.
- **No hook goes in a project's tracked settings.** That is ADR-0210's
  rule, and it has a second reason here: Grok Build imports hooks from
  `.claude/settings.json` by default and would run each rail twice.
- **How a user installs it.** One command per harness, from this
  repository's marketplace: `claude plugin install shuyi-studio
  --marketplace ibasho-corp/shuyi-crew`, and the Codex and Grok Build
  equivalents. A `shuyi-crew` command that prints the right line for
  the harnesses it finds is part of the hook ticket. Having the engine's
  `shuyi new` install it is an engine request, made when the plugin
  exists, not now.

## 8. The cost of upkeep

| Harness | Releases, 2025-12-15 to 2026-12-15 | Changes touching a plugin | Source |
| --- | --- | --- | --- |
| Claude Code | **307** npm versions (~25 a month); 54 since mods went on by default | 175 changelog lines that change, remove or deprecate hooks, plugins, mods or the status line. Mod API changes after mods went on by default: `$.ui.backdrop` removed (2.1.319); one band row per mod (2.1.323); `{refuse}` drops the whole plugin (2.1.326); `/compact` output moved, which "breaks mods that match" (2.1.333); hook budget 10 s → 40 s (2.1.339). An unknown event name refuses the whole module | `registry.npmjs.org/@anthropic-ai/claude-code`; [changelog][cc-changelog] |
| Codex | **132** stable releases (~2.5 a week) plus 970 pre-releases | 18 listed: custom prompts removed (0.118.0); hooks off on Windows for 0.117–0.119; `codex_hooks` renamed `hooks` (0.129.0); profiles moved (0.134.0); hook schemas tightened (0.136.0); plugin manifest moved (0.146.0); hook trust bound to contents (0.164.0); `onFailure` (0.173.0) | GitHub releases API, `openai/codex` |
| Grok Build | ~38 desktop minors (2.3 → 3.34); about 65–70 changelog posts | hooks became parallel and merged (2026-01-08); plugins launched (2.5); Agents Window not on VS Code (3.0); **renamed, and the CLI replaced, on 2026-11-30** | `cursor.com/changelog`, `grok.com/product/build/changelog` |
| VS Code | weekly since 1.111 (2026-03-09); 1.150 on 2026-12-09 | the stable API keeps a "best effort" not to break; Copilot's Local hook harness is removed in 2027-02 | `code.visualstudio.com/updates` |

**What a broken plugin does to a session:**

- **Claude Code.** A settings hook that crashes or exits other than
  0 or 2 lets the action through. One that hangs holds its event up to
  its timeout, **600 s by default**, so every studio hook sets a short
  `timeout`. A mod hook that throws, times out (40 s) or returns a bad
  tree is skipped alone. A module that fails to load leaves the skills
  loaded. Three crashes of the hooks worker unload every user mod until
  `/reload-plugins`. One fail-*closed* case: since 2.1.299, an action a
  plugin hook could block is refused when the hook can't be handed it.
- **Codex.** A hook that errors, times out or prints an unsupported
  field is reported, and the action proceeds. A changed hook is
  **skipped until re-trusted**, so after each update the rails are off
  until the user reviews them, and the CLI's own checks are what holds.
- **Grok Build.** A crash or timeout fails open, and a hook that fails
  to start shows in its Hooks output channel. Malformed JSON on a
  permission hook **blocks**, so the no-`shuyi-crew.ron` path prints
  nothing at all.
- **Everywhere.** Each harness has a switch that turns hooks off.
  Then the CLI's own refusals are what holds (ADR-0187 §6): the
  charter refusal and `push-main`'s floor (§5). Claims don't hold
  today: `land` does not look at them, so a run can commit and land a
  resource another run holds exclusively. 0044 adds the guard that
  holds with every hook off: `land` runs the same claim check on the
  branch's changed paths before it lands, and refuses a path whose
  exclusive resource another live run holds. Once it does, a missing
  hook makes a claim slower to bite, never weaker.

The plan that follows from these numbers: pin
`engines.claude-code` (honoured from 2.1.323), test the mod on every
surface with `claude plugin test`, and add each Studio part to 3768's
gap ledger so a release note that breaks it is caught.

## 9. Recommendation

**Claude Code first, as one plugin, `shuyi-studio`, that is both a mod
and a set of settings hooks.** The pane is the shift Nick asked for.
It sits docked beside the chat in the terminal, the desktop app and VS
Code, and shows what the runs are doing, why each item waits, the
questions waiting for the user, and the messages between sessions.
Each of those has buttons, and a press puts the person's answer into
the chat. The settings hooks hold the claim rail, which has no other
home yet, and later the compaction re-inject (0042) and the message
hooks (3731). They refuse before the agent acts, with the CLI's own
words. The mod never loosens a permission and sends nothing off the
machine.

**Codex second.** Its hooks give the same rails. A status line in the
terminal and, once checked, a panel in the desktop app give a smaller
pane. Questions come one at a time as forms.

**Grok Build third.** Hooks for the rails, with re-injection riding on
`postToolUse`. It has no pane: a plugin there draws nothing, and its
pane would be a separate VS Code extension. That isn't built until
3717's eval shows the studio is used there.

What Claude Code can't do: play real video or sound inside the pane
(the pane plays animated drawings at full rate, and real video opens
beside it in the built-in browser, §4a), draw on mobile, or let a pane
button prove that the person pressed it (§6 item 6).

## 10. Nick's review of the pane (2026-12-15)

Nick reviewed four sketches of the pane, each saved as a standalone page
in [`3721-pane-sketches/`](3721-pane-sketches/): `pane-v1.html` (the
first), `pane-v2.html` and `pane-v3.html` (his checkpoints), and
`pane-v4.html`, which he signed off ("v4 non isometric looks quite nice
and I think any more refinement can come after it ships"). The
alternates the designers made beside them are kept for comparison.
What each round changed, and why:

1. **A goal, not a count.** The user says "let's work on 3D rendering
   today", and the ready work of that goal is picked up to a capacity
   nobody sets. The cap is already automatic: `run_cap` with no count is
   the machine's fit (0003, 0007; 10 on Nick's machine, bound by memory).
   The count came from wording: the `conduct` skill triggers on "run N
   tickets at once" and says "up to the user's agent count". Which
   tickets the goal takes is the conductor's judgment, not code's: it
   reads the open tickets, picks those that belong to the goal, writes
   a short title in the user's words, and sends only what no ticket
   covers to 3737's plan step. The planner already runs what is
   unblocked and ranks by critical path, so the work that frees the
   most goes first. Nick: "it can be the title, and it can be chosen
   succinctly and accurately, but otherwise building a lookup table or
   whatever is not what we want." Two pieces are missing: `course`
   recording the title the conductor chose, and a cap that reads the
   harness's usage window.
2. **The crew as a picture, not a list.** Coloured dots first, as
   Claude Code's workflow overview draws them; then, after Nick pointed
   at [Lot Map](https://www.claudemod.com/mods/lot-map) and
   [Habblaud](https://www.claudemod.com/mods/habblaud), a dark studio
   map: today's goal glows at the hub, ringed by one segment per piece in
   its state's colour; a room per group on a spoke, thicker where more
   work went; pixel workers at desks in each room (blue working, coral
   hand raised when one needs the user, amber hourglass waiting, red
   storm cloud for a snag, gray landed, with crates and confetti); a
   dashed thread where two sessions talk. A legend names every emote,
   and each room has a pixel icon from a fixed set, taken in the rooms'
   order (the sketches' "areas" are the conductor's groups, §6 item
   12). The sprites are original.
3. **Clips at full rate** (§4a).
4. **Next work in groups, not by ticket title:** a bar and chips such
   as "2 shadow pieces · after your answer". The conductor names the
   groups and writes each line; the CLI records them and counts each
   group's ready, running, waiting and landed work, so the pane holds
   no logic and calls no model.
5. **The level control** is a small slider with four labelled,
   colour-coded stops and one line saying what the chosen level means.
6. **No ids, branches or paths in anything the user reads.** The first
   sketch showed "Edit refused: src/registry.rs is claimed by t0045.
   Work elsewhere or reply E212": the agent's refusal text, shown in the
   transcript because a hook's deny reason is. The refusal now carries
   two texts written by the CLI: one for the agent (what happened, its
   next step, that it is not the user's question) and one for the user
   ("Shadows is waiting for lighting to finish the shared shader.
   Nothing for you to do."). The mod draws the user's text on the tool's
   row and turns that worker amber. A test keeps ids, branches, paths
   and hold codes out of every user string.

One limit carries into the build: the v4 sketch holds about 47 KB of
drawing, and one `Svg` takes at most 131,072 characters, so the pane
reuses its sprites as `<symbol>`s and draws only what changed.

## Sources

[cc-mods]: https://code.claude.com/docs/en/plugins/mods/overview
[cc-mods-ui]: https://code.claude.com/docs/en/plugins/mods/interface
[cc-mods-admin]: https://code.claude.com/docs/en/plugins/mods/admin
[cc-manifest]: https://code.claude.com/docs/en/plugins-reference
[cc-hooks]: https://code.claude.com/docs/en/hooks
[cc-perm]: https://code.claude.com/docs/en/permissions
[cc-install]: https://code.claude.com/docs/en/plugins/install
[cc-publish]: https://code.claude.com/docs/en/plugins/publish
[cc-changelog]: https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md
[cx-hooks]: https://learn.chatgpt.com/docs/hooks
[cx-plugins]: https://developers.openai.com/plugins/build/plugins
[cx-submit]: https://developers.openai.com/plugins/deploy/submission
[cx-statusline]: https://github.com/openai/codex/blob/main/codex-rs/skills/src/assets/samples/create-statusline/SKILL.md
[cx-ext]: https://github.com/openai/mcp-extensions/blob/main/docs/spec.md
[gb-hooks]: https://docs.grok.com/build/agents-window/hooks
[gb-plugins]: https://docs.grok.com/build/agents-window/reference/plugins
[ms-tou]: https://aka.ms/vsmarketplace-ToU

- Claude Code mods, local reference for build 2.1.345: the
  `plugin-authoring` skill's `reference.md`, `examples/` and
  `types/claude-code.d.ts` (written by Claude Code 2.1.345).
- Mods overview, interface, reference, events, api, admin,
  troubleshoot; hooks; permissions; statusline; plugins install,
  publish and manifest reference; agent view; scheduled tasks: all at
  `code.claude.com/docs/en/…`, read 2026-12-15.
- Codex: `learn.chatgpt.com/docs/{hooks,plugins,config-file/*,
  notifications,automations,agent-configuration/subagents}`,
  `developers.openai.com/plugins/*`, and the `openai/codex` source at
  `rust-v0.177.4` and at `main` of 2026-12-15 (`config.schema.json`,
  `features/src/lib.rs`, `codex-mcp/src/elicitation.rs`,
  `cli/src/{queue_cmd,plugin_cmd}.rs`).
- Grok Build: `docs.grok.com/build/{agents-window/hooks,
  agents-window/plugins, agents-window/reference/third-party-hooks,
  agents-window/extension-api, agents-window/mcp, features/hooks,
  features/workflows}`; `grok.com/news/cursor-is-now-grok-build`
  (2026-11-30); `cursor.com/terms-of-service` (2026-09-03).
- VS Code: `code.visualstudio.com/api/references/contribution-points`,
  `…/docs/agent-customization/hooks` (2026-12-09); Open VSX publishing
  wiki (2026-02-26).
- Shuyi Crew at 27fdb82: `shuyi-crew --help`, `docs/{status,charter,
  live-state,land,shuyi-crew-ron}.md`, `crates/shuyi-crew/harnesses.ron`,
  and runs in a throwaway repository.
