---
id: "0116"
title: shuyi-crew init offers Shuyi Studio to every teammate, kept up to date, through the project's Claude Code settings
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0116 — `init` offers Shuyi Studio to every teammate, kept up to date

## Context

0115 made Shuyi Studio one step to install from this repository's own
marketplace, and its band installs and updates `shuyi-crew`. Two things
are still left to each person: adding the plugin, and turning on the
marketplace's auto-update. Claude Code leaves that switch off for a
third-party marketplace, and neither manifest can turn it on (its plugin
docs, read 2026-12-19). A project's `.claude/settings.json` can do both
for everyone who trusts the folder:

```json
{
  "extraKnownMarketplaces": {
    "shuyi-crew": {
      "source": { "source": "github", "repo": "ibasho-corp/shuyi-crew" },
      "autoUpdate": true
    }
  },
  "enabledPlugins": { "shuyi-studio@shuyi-crew": true }
}
```

With those lines committed, Claude Code offers Studio to each teammate on
their first trusted session and keeps it up to date, and Studio's band
then never asks for auto-update (0115's `asksAutoUpdate`). Nick wants no
multi-prompt setup (2026-12-19). `shuyi-crew init game` (0111) already
writes a game's `shuyi-crew.ron`, so it is where these lines are written
too.

**Ready on landing:** its one blocker, 0115, lands in the same pull
request that writes it (117).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/game_cmd.rs`, `crates/shuyi-crew/src/game.rs`, `crates/shuyi-crew/tests/game.rs`, `docs/game-items.md`, `docs/studio-plugins.md`, `studio/README.md`, `CHANGELOG.md`

**In:**
- `shuyi-crew init game` also writes the two entries above into the
  project's `.claude/settings.json`: it creates the file where there is
  none, and where there is one it adds only the two keys' `shuyi-crew`
  entries. It keeps every other key and value, and refuses, writing
  nothing, a file it can't read as JSON or one whose entries already say
  otherwise.
- A way to do the same in a project that already has its
  `shuyi-crew.ron` (the engine, this repository): `shuyi-crew init
  studio`, or the implementer's better name, with the same rules.
- The docs say the lines once (`docs/studio-plugins.md`), and the
  0115 guard (`tests/install_story.rs`) holds them to the marketplace's
  name and repository.

**Out (do not do):**
- Writing a person's own settings (`~/.claude`): only the project's.
- Codex and Grok Build: their own tickets (0048, 0049).

## Implementation steps

1. Check Claude Code's settings docs on the day: the entry's schema
   (`extraKnownMarketplaces`, `enabledPlugins`) and what a folder that
   isn't trusted yet does with them.
2. The JSON merge, with its tests (no file, a file with other keys, a
   file it can't read, entries that differ).
3. The command for an existing project, the docs, and a changelog line.

## Acceptance criteria

- [ ] `init game` in a new game writes `.claude/settings.json` with the
      two entries, and a second run changes nothing.
- [ ] In a project with its own `.claude/settings.json`, every other key
      is kept as it was; an unreadable file or a conflicting entry is
      refused, with nothing written.
- [ ] An existing project gets the same entries from one command.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/game.rs`: each case of the merge above, and the second run.
- The install-story guard covers the new lines.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
