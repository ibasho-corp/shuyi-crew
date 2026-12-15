# Shuyi Studio in the harnesses

> **Draft** (ticket 3721). The evidence is
> [`research/3721-harness-plugins.md`](research/3721-harness-plugins.md).
> Each build ticket checks its harness's docs again on the day it starts,
> because every vendor ships weekly.

Shuyi Studio is one package, `shuyi-studio`, in [`studio/`](../studio/README.md).
It makes the harness the user already works in the one pane for Shuyi
Crew's work. It holds no state and no logic of its own: every surface
reads a `shuyi-crew` answer, and every rail asks `shuyi-crew` (Shuyi
Engine's ADR-0187 §6).

## Three parts

1. **The rails: the harness's settings hooks.** Each hook is one call,
   `shuyi-crew hook <harness> <event>`, reading the harness's JSON on
   stdin and answering in the harness's JSON. The command finds the
   project's root from the hook's `cwd`.
   - In a repository without a `shuyi-crew.ron` it prints nothing and
     exits 0 (`AGENTS.md`, rule 6).
   - Where `shuyi-crew` starts but can't do its work (an unreadable
     store, a failing `resources` command, git missing), it exits 0
     and adds one line per session naming the checks that are off
     (3731).
   - Where `shuyi-crew` can't start (not on `PATH`), the hook can't
     print that line. In Claude Code the mod's `session.start` runs
     `shuyi-crew --version` through `$.process`, and where a
     `shuyi-crew.ron` exists and the CLI can't start, the band says
     once which checks are off (0046). In Codex and Grok Build the
     harness reports a hook that fails to start (Codex in its TUI, Grok
     Build in its Hooks output channel), and that is the warning there.
   - A hook only refuses (`deny`) or adds context. It never allows,
     never asks and never changes the permission mode. The refusal's
     words are the CLI's.
   - Every hook sets a short `timeout`. A command hook's default is
     600 s in Claude Code and in Codex.
2. **The pane: Claude Code's mod** (a hooks module in the same plugin).
   It draws and holds no rule. Under the mods guard (managed settings,
   or a Team or Enterprise login) a user's mod hooks on settings events
   don't run, which is why the rails are part 1 and not the mod.
3. **Skills.** Shuyi Crew's `conduct` skill, shipped in the plugin, so
   a project that installs the plugin has it. A test keeps the
   plugin's copy equal to `.claude/skills/conduct/`.

## The rails

| Rail | Event (Claude Code; Codex the same; Grok Build in brackets) | Asks the CLI | Built by |
| --- | --- | --- | --- |
| Claims before a commit | `PreToolUse` `Bash` whose command is `git commit` (`beforeShellExecution`) | `claim --staged` | the Claude Code build ticket |
| Claims on an edit | `PreToolUse` `Edit\|Write\|MultiEdit\|NotebookEdit` (`apply_patch`; `preToolUse` `Write`) | `claim --check <path>`: denies only what a claim would refuse | the same |
| Re-inject after a compaction | `SessionStart` `compact`, `PreCompact` (`preCompact` records; the next `postToolUse` injects) | `journal --compacted`, `journal --handoff`, `status` | 0042 |
| Sub-agent ceiling | `PreToolUse` `Agent` (`spawn_agent`; `subagentStart`) | 0042's count | 0042 |
| Messages | `PreToolUse` on edits, `UserPromptSubmit`, `PostToolUse`, `Stop`, `SubagentStop` | `say --auto`, `inbox --hook` | 3731 |
| Floor | `PreToolUse` `Bash` whose command is `git push` | 3719's floor query | 3719 |

**No per-edit checks.** A game's own template hook runs its checks
after each edit (engine#3486). The plugin doesn't run them a second
time.

**Writes inside `Bash`** escape every edit hook, and the commit's claim
holds only where its hook runs. `land` doesn't look at claims today, so
with hooks off, a Codex hook awaiting re-trust, or a `Bash` write
committed by a command the hook doesn't read as `git commit` (a script
that commits), nothing stops a run committing and landing a path whose
exclusive resource another run holds. The guard that holds with
every hook off comes with 0044: `land` runs the same claim check on
the branch's changed paths before it lands, and refuses a path whose
exclusive resource another live run holds.

## The pane (Claude Code)

Nick signed off the sketch
[`research/3721-pane-sketches/pane-v4.html`](research/3721-pane-sketches/pane-v4.html)
on 2026-12-15. The pane is built to look like it; refinement comes after
it ships. The user names a goal in the chat ("let's work on 3D rendering
today"), never a count: the cap is the machine's fit. The judgment is the
conductor's: it picks the goal's tickets from the open ones, writes the
course's title in the user's words, names its groups and writes a plain
line for a group or a waiting item. The CLI records those choices and
counts; the pane draws them.

| Section | Reads | A button does |
| --- | --- | --- |
| Today's goal, with "automatic, up to N at once" | the course's title, which the conductor writes in the user's words and `course` records (3732), the cap | nothing |
| The studio map: today's goal at the hub, ringed by one segment per piece; a room per group on a spoke; pixel workers in each room, in their state's pose and colour; a thread where two sessions talk; a legend of every emote | the store-only snapshot (`status --pane --json`): runs, states, the conductor's groups, unread threads | nothing (hovering a room or a thread says what it is) |
| Needs you: the question, both options playing in step, what the answer frees | `questions --json` (3751), each option's clip from the project's clip command | puts the person's answer in the chat as their own words; "Full size" opens the real video beside the chat |
| Up next, by group: a bar and chips, never ticket titles | the snapshot's `groups`: the CLI's count of each group's ready, running, waiting and landed work, with the conductor's line ("after your answer") | nothing |
| How much I ask you: a slider of four labelled, colour-coded stops | `status` (3710's `direction`) | puts "set the level to …" in the chat |

States and their colours, everywhere: working blue, needs you coral,
waiting amber, snag red, landed gray, talking a dashed purple thread.
The user never reads an event id, a branch, a file path, a ticket id or
a hold code: a test checks every string the pane draws.

- **Where it shows.** A pane docked beside the transcript, opened with
  `/studio` or on its own when the window is wide enough. A one-line
  band above the prompt: one dot per piece in its state's colour,
  "3 of 13 landed", and a "1 needs you" pill. A toast when a question
  arrives.
- **How it draws.** The map, the clips and the slider are each one `Svg`
  with `isInteractive`, so CSS and SMIL animation run at the screen's
  rate. The sprites are `<symbol>`s drawn once and reused, since one
  `Svg` holds at most 131,072 characters. The terminal has no `Svg`: it
  shows the band's dots, a line per group and the question as text.
- **How it refreshes.** A `$.clock` timer and `turn.complete`, each
  calling one store-only `shuyi-crew` command, never the project's
  commands.
- **Why buttons write into the chat.** The CLI can't tell a call the mod
  made from one the agent made: both run as the same user. A state
  change therefore goes through the chat, which holds the read id
  (ADR-0187 §4), and is recorded with `via: conductor-chat`. Whether a
  pane button can carry a floor answer is 3712's decision, and until
  Nick makes it, it can't.
- **Clips.** In the pane, both options play in one animated `Svg`, in
  step, at the screen's rate, with pause and half speed. "Full size"
  opens a page `shuyi-crew` serves on `127.0.0.1` in the desktop app's
  built-in browser, where the real video plays. A clip is never
  published as an artifact unless the person says yes, because that
  uploads it.
- **A refusal has two texts.** The agent reads what happened and what
  to do next. The person sees one calm line on the tool's row ("Shadows
  is waiting for lighting to finish the shared shader. Nothing for you
  to do.") and that worker turns amber. The CLI writes both.
- **Fails open.** `register` hooks only `session.start`, which checks
  for `shuyi-crew.ron` and only then opens the rest. A hook that throws
  is skipped alone.
- **Sends nothing.** No `$.http`, no `$.telemetry`, no `$.model`, and
  `network: { hosts: [] }` in the manifest. The build ticket checks
  `claude plugin validate`'s `calls:` line.

## Codex and Grok Build

- **Codex.** The same rails, in Codex's hooks file. Each hook runs only
  once the user trusts it, and after an update it is skipped until
  trusted again. The pane is smaller:
  - a status line in the terminal from a `shuyi-crew` MCP server;
  - questions as elicitation forms, one at a time;
  - the desktop app's thread panel, once its build shows that a locally
    installed plugin's panel renders in a Codex thread;
  - `codex queue` delivers a pointer to a waiting session.
- **Grok Build (Cursor).** The same rails, in its own format. A
  permission hook that prints malformed JSON blocks, so the
  no-`shuyi-crew.ron` path prints nothing. It has no pane. A VS Code
  extension for its editor waits for 3717's eval.

## Install and update

```sh
claude plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
```

The marketplace is this repository's `.claude-plugin/marketplace.json`,
which Codex also reads. Auto-update is off by default for a third-party
marketplace in Claude Code, so the plugin's band says when its version
is older than the `shuyi-crew` it calls. The plugin pins
`engines.claude-code`.
