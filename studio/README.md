# Shuyi Studio

Shuyi Studio makes Claude Code the one pane for Shuyi Crew's work: a pane
docked beside the chat that draws the studio map (today's goal, a room
per group at work, a pixel worker at each desk in its state), what comes up next,
and how much Claude asks you; a one-line band above the prompt; and the
hooks that check Shuyi Crew's claims before an edit or a commit. Its
design is [`docs/studio-plugins.md`](../docs/studio-plugins.md). In
Codex it holds the same hooks and a status line in the terminal
([*In Codex*](#in-codex), ticket 0048), and in Grok Build the same hooks
([*In Grok Build*](#in-grok-build), ticket 0049).

## Install

One step, then one press. Studio comes from this repository's own
marketplace, and installs and updates the `shuyi-crew` it calls itself.

1. **Install the plugin** (Claude Code 2.1.345 or later). In a session:

   ```text
   /plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
   ```

   From a shell, `claude plugin install shuyi-studio --marketplace
   ibasho-corp/shuyi-crew`. In the desktop app: + next to the prompt box,
   Plugins, Add marketplace with `ibasho-corp/shuyi-crew`, then Add
   plugin. Each adds the marketplace and the plugin together.
2. **Press *Install Shuyi Crew*** in the band above the prompt, in a
   repository with a `shuyi-crew.ron`. It runs `cargo install shuyi-crew`
   at the plugin's own version, and the studio starts once it is done.
   Where Rust's cargo isn't installed, the band says so and names
   rustup.rs.

**Updates.** Only released versions reach you: the marketplace names
the newest release, never what is merged on `main` in between. Turn on
auto-update once, and each new release of the plugin arrives by itself: `/plugin, Marketplaces, shuyi-crew, Enable
auto-update` (Claude Code leaves it off for a marketplace like this one,
and the band asks once). A project can offer Studio to everyone in it,
auto-update on, with `shuyi-crew init studio`, which writes the lines
into its `.claude/settings.json` (`init game` writes them for a new
game; [the lines](../docs/studio-plugins.md#for-every-teammate)). When
the plugin is newer than `shuyi-crew`,
the band offers *Update Shuyi Crew*, one press again. It works while
other chats use `shuyi-crew`, on Windows too, and an update that fails
leaves the old version running.

Before `shuyi-crew` is installed, every hook does nothing and exits 0,
and the band says the checks before an edit and a commit are off. `shuyi-crew
studio install` prints the install line for each harness it finds.

## In Codex

Codex reads the same folder: its own manifest, `plugin.json` at the
folder's root, names `hooks/codex.json`, and `mcp.json` starts the status
line's server, `shuyi-crew mcp`. Claude Code reads none of them, and
Codex reads neither Claude Code's manifest nor its hooks file; both
take the `conduct` skill. Install `shuyi-crew` first (`cargo
install shuyi-crew --locked`), then, from a shell:

```text
codex plugin marketplace add ibasho-corp/shuyi-crew && codex plugin add shuyi-studio@shuyi-crew
```

or, in Codex, `/plugins`, and add Shuyi Studio from the `shuyi-crew`
marketplace; start a new session after. Then:

- **Trust its hooks once.** Codex runs a plugin's hook only after you
  trust it, and it records that trust against the hooks file's content:
  **each update that changes `hooks/codex.json` asks for your trust
  again**, and until then those hooks are skipped (the claim checks then
  hold only at `shuyi-crew land`). An update of `shuyi-crew` alone asks
  nothing, as every hook is the one line `shuyi-crew hook codex <event>`.
- **Pick the status line** with `/statusline`, *Choose a status line
  provider*, Shuyi Studio: a dot per piece in its state's colour, "3 of
  13 landed", "1 needs you". It reads Shuyi Crew's store about once a
  second and runs none of the project's commands. A Codex release that
  still has custom status lines as an experiment (0.177.4) wants it
  turned on in `/experimental`, and a restart, first.

The hooks are `PreToolUse` on `apply_patch` (the edit's claim check,
5 s) and on `Bash` (a `git commit`'s claim, 30 s; any other command
passes untouched). Where `shuyi-crew` isn't installed, Codex says a hook
failed to start, and the action goes on. Codex's public plugin directory
refuses plugins with hooks, so Studio comes only from this repository's
marketplace.

These follow Codex's docs as read on 2026-12-19; no real Codex has run
them yet, as installing it needs a sign-in (ticket 0140).

## In Grok Build

Grok Build (Cursor until 2026-11-30) reads the same folder too: its own
manifest, `.cursor-plugin/plugin.json`, names `hooks/grok-build.json`
and no MCP server, so it starts neither Codex's server nor Claude Code's
mod. It has no pane: a Grok Build plugin draws nothing. Install
`shuyi-crew` first (`cargo install shuyi-crew --locked`), then, for its
terminal UI:

```text
grok plugin marketplace add ibasho-corp/shuyi-crew && grok plugin install shuyi-studio
```

The hooks are `beforeShellExecution` (a `git commit`'s claim, 30 s; any
other command passes untouched) and `preToolUse` on `Write` (the
write's claim check, 5 s), with 0042's compaction and sub-agent hooks.
Each refuses in the CLI's words or says nothing; none ever allows or
asks. A refusal carries both Grok Build's answers, the Agents Window's
`permission` and `grok`'s `decision`, so each surface finds its own.
`grok` also runs Claude Code's plugins: there the Claude Code hooks say
nothing, so a call is refused once. Grok Build imports the hooks in a
project's `.claude/settings.json` too, which is one more reason Studio
never puts a hook there.

These follow Grok Build's docs as read on 2026-12-20; no real Grok Build
has run them yet, as installing it needs a sign-in (ticket 0162).

## What it holds

- **`hooks/claude-code.json`**, the settings hooks, each in exec form,
  started through git and `hooks/rail.sh`, which does nothing until
  `shuyi-crew` is installed:
  before a `git` command (`claim --staged` for a commit, 30 s), before an
  edit (`claim --check`, 5 s), and `Stop` on the conductor's chat (the
  course's loop, 60 s). They only deny or add context, in the CLI's
  words; they never allow, ask or change the permission mode. They run
  under the mods guard too.
- **The mod**, `hooks/register.tsx` and the drawings beside it: the pane
  (`/studio`, or on its own in a wide window), the band, a toast when a
  question arrives, and a refused edit's row in the CLI's plain words. Under
  the map, one line names the pull requests that haven't been watched live
  for more than five minutes, the reason on hover (ticket 0260). A
  press that would change the studio's state (the level) puts your words
  in the chat and does nothing else. In the desktop app, a press on a
  worker opens its own chat; one that needs you asks there, with a button
  for each answer (ticket 0097). While that chat waits for you,
  other workers' messages that don't concern its files are kept for its
  next turn. In a session that ran the `conduct`
  skill, it compacts the chat at 400K tokens, at the end of the
  conductor's own turn (`hooks/compact.ts`), never a worker's or a
  sub-agent's (ticket 0122); in the Claude desktop app, by running
  `/compact` (ticket 0244). Where each worker has a chat of its own, it sets
  Claude Code's own compaction point to 400K for that one chat instead, as
  the app might start no more workers after a `/compact`. If it fails,
  the band says once the chat is past 400K, and you type `/compact`
  yourself. In that same chat, while a
  course or a run is on, two notices that need nothing start no turn: a
  worker that only waits on its own background work, and CodeRabbit's
  comment that it won't review a pull request, which leaves one line. Both
  are counted (`shuyi-crew journal held`) and go with the next prompt, and
  a reply that is only "·" isn't drawn in the desktop app (ticket 0262,
  `hooks/notices.ts`).
- **`plugin.json`, `mcp.json` and `hooks/codex.json`**, Codex's
  manifest, its MCP server and its hooks ([*In Codex*](#in-codex)).
- **`.cursor-plugin/plugin.json` and `hooks/grok-build.json`**, Grok
  Build's manifest and its hooks ([*In Grok Build*](#in-grok-build)).
- **The `conduct` skill**, `skills/conduct/`. It is the skill's one
  text: this repository's `.claude/skills/conduct/SKILL.md` points here.
  Beside it, `skills/conduct/scripts/wave.js`, an example Claude Code
  workflow script that launches one wave from a `step` answer.

**It never touches your permission settings.** `shuyi-crew harness
allowlist claude-code` prints the allowlist proposed for a conductor's
unattended workers, with one `PermissionRequest` hook that denies a
worker's call outside it while you are away (hands-off) instead of
leaving it at a prompt. Adding it to your settings is yours to do, and
this plugin's own hooks file never registers that event.

**It fails open.** In a repository without a `shuyi-crew.ron`, every
hook prints nothing and the mod draws nothing, so it can never stall a
session on another project (`AGENTS.md`, rule 6). **It sends nothing
off your machine:** no network, telemetry or model call (`network: { hosts: []
}`); the only network use is git's own, the claim refs, and cargo's
when you press *Install Shuyi Crew*.

## Develop

```sh
claude plugin validate --strict studio
claude plugin test studio
```

CI runs both, and `cargo nextest run` feeds each settings hook its
documented input. It lives in this folder for now, and moves to its own
repository, `ibasho-corp/shuyi-studio`, when its release cadence or its
contributors pull apart from Shuyi Crew's (ticket 0004, parked).
