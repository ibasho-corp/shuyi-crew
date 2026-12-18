# Shuyi Studio

Shuyi Studio makes Claude Code the one pane for Shuyi Crew's work: a pane
docked beside the chat that draws the studio map (today's goal, a room
per group, a pixel worker per piece in its state), what comes up next,
and how much Claude asks you; a one-line band above the prompt; and the
hooks that check Shuyi Crew's claims before an edit or a commit. Its
design is [`docs/studio-plugins.md`](../docs/studio-plugins.md). Codex
and Grok Build come next (tickets 0048 and 0049).

## Install

In a terminal session of Claude Code 2.1.345 or later:

```text
/plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
```

From a shell:

```sh
claude plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
```

In the desktop app: + next to the prompt box, Plugins, Add marketplace
with `ibasho-corp/shuyi-crew`, then Add plugin. Auto-update is off for a
marketplace like this one: the band says when the plugin is older than
the `shuyi-crew` it calls, and `claude plugin update shuyi-studio`
updates it. `shuyi-crew studio install` prints the line for each harness
it finds.

`shuyi-crew` must be on `PATH`: every hook is one call,
`shuyi-crew hook claude-code <event>`, and the pane reads `shuyi-crew
status --pane --json`. Where it isn't, the band says once that the
checks before an edit and a commit are off.

## What it holds

- **`hooks/claude-code.json`**, the settings hooks, each in exec form:
  before a `git` command (`claim --staged` for a commit, 30 s), before an
  edit (`claim --check`, 5 s), and `Stop` on the conductor's chat (the
  course's loop, 60 s). They only deny or add context, in the CLI's
  words; they never allow, ask or change the permission mode. They run
  under the mods guard too.
- **The mod**, `hooks/register.tsx` and the drawings beside it: the pane
  (`/studio`, or on its own in a wide window), the band, a toast when a
  question arrives, and a refused edit's row in the CLI's plain words. A
  press that would change the studio's state (the level) puts your words
  in the chat and does nothing else.
- **The `conduct` skill**, `skills/conduct/`. It is the skill's one
  text: this repository's `.claude/skills/conduct/SKILL.md` points here.

**It fails open.** In a repository without a `shuyi-crew.ron`, every
hook prints nothing and the mod draws nothing, so it can never stall a
session on another project (`AGENTS.md`, rule 6). **It sends nothing
anywhere:** no network, telemetry or model call (`network: { hosts: []
}`); the only network use is git's own, the claim refs.

## Develop

```sh
claude plugin validate --strict studio
claude plugin test studio
```

CI runs both, and `cargo nextest run` feeds each settings hook its
documented input. It lives in this folder for now, and moves to its own
repository, `ibasho-corp/shuyi-studio`, when its release cadence or its
contributors pull apart from Shuyi Crew's (ticket 0004, parked).
