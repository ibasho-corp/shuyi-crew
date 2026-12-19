---
id: "0115"
title: Shuyi Studio installs in one step from the plugin channel and keeps itself and its shuyi-crew up to date
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: decision
completed:
---

# 0115 — Shuyi Studio installs in one step and keeps itself up to date

## Context

On 2026-12-19 Nick loaded Shuyi Studio in the desktop app, and it took
three prompts and two hand-run installs. "It shouldn't require me
prompting. It should be distributed in whatever official channel, as a
mod or plugin, and receive updates through the official channel. It
should be easy, not a multi-prompt setup" (Nick, 2026-12-19). It must
be fixed before 0.3.0 ships (0073), because 0.3.0 is the release that
puts Studio beside the chat in another project.

What it takes today (0046, `studio/README.md`, `docs/studio-plugins.md`,
*Install and update*):

1. **Two installs, by two tools.** The plugin comes from this
   repository's marketplace (`claude plugin install shuyi-studio
   --marketplace ibasho-corp/shuyi-crew`, or in the desktop app: +,
   Plugins, Add marketplace, Add plugin). The `shuyi-crew` program it
   calls comes separately, from `cargo install shuyi-crew --locked`,
   and has to be on `PATH`. Neither install does the other.
2. **Without `shuyi-crew`, Studio is broken, not just empty.** The pane
   and the band only say that the checks are off. Each settings hook in
   `studio/hooks/claude-code.json` (edits, `git`, `Stop`) runs the
   command `shuyi-crew` by name and fails to start, on every edit and
   every turn.
3. **No updates by themselves.** Claude Code turns auto-update off by
   default for a third-party marketplace, so the plugin stays at the
   version it was installed at until someone runs `claude plugin update
   shuyi-studio`. `shuyi-crew` is updated only by running `cargo
   install` again by hand. The band says when the two disagree, but it
   doesn't fix it.

Nick doesn't want to be asked technical questions. Where Studio is
listed is a product decision (what goes public), so it is below in
*Nick input*. Everything else is decided here.

Builds on 0044 (`shuyi-crew studio install`, the line per harness),
0046 (the plugin), 0108 (the mod passes the checker) and 0073 (the
release, which this now blocks).

## Nick input

**Decision:** should Shuyi Studio be submitted to Anthropic's official
Claude plugin directory, the catalog that the desktop app and
`/plugin` list with updates turned on, or stay only in this
repository's own marketplace, where Claude Code leaves auto-update off
until the user turns it on? Submitting makes it public in Anthropic's
catalog, and each version gets Anthropic's review before it reaches
users. The work below holds either way. The one difference is whether
step 4 submits to the directory, or only makes this marketplace update
by itself as far as Claude Code allows.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/hooks/claude-code.json`, `studio/.claude-plugin/plugin.json`, `studio/README.md`, `studio/tests/pane.test.tsx`, `.claude-plugin/marketplace.json`, `crates/shuyi-crew/src/studio.rs`, `docs/studio-plugins.md`, `CHANGELOG.md`

**In:**
- **One install.** Installing the plugin is the whole install. In the
  desktop app that is one action from Plugins, and in a terminal one
  line. `shuyi-studio` then gets `shuyi-crew` by itself. The plugin
  names the `shuyi-crew` version it needs, the one it ships with (the
  versions already move together). On `session.start`, in a
  repository with a `shuyi-crew.ron`, where `shuyi-crew` is missing or
  older than that version, the band shows one button, "Install Shuyi
  Crew <version>" ("Update…" when it is older), which runs `cargo
  install shuyi-crew --version <version> --locked` through
  `$.process`. While it runs the band shows its progress, it says so
  if it fails, and the pane redraws once it is done. One press, with
  no chat prompt, no terminal and no second tool. Where `cargo` itself
  is missing, the band says so in one line and names rustup.
- **Hooks don't fail when `shuyi-crew` is missing.** Until `shuyi-crew`
  is installed, no settings hook shows an error, on any edit, `git`
  command or turn. The rails start working once it is there, with no
  restart. How is the implementer's choice (for example, start the
  hooks from the plugin's root through a launcher that exits 0 when
  `shuyi-crew` isn't found, or move them into the mod where the guard
  allows), as long as AGENTS.md rule 6 still holds and the rails still
  run under the mods guard (docs/studio-plugins.md, *Three parts*).
- **Updates by themselves.** A new plugin version reaches users through
  the plugin channel with nothing for them to run: through the
  official directory if Nick says yes, otherwise through this
  marketplace with auto-update on wherever its manifest can ask for it.
  Where Claude Code doesn't let a third-party marketplace turn that on,
  the README and the band say how in one line ("Plugins, shuyi-crew,
  Auto-update"). Once the plugin has moved, the bullet above brings
  `shuyi-crew` up to the plugin's version with the same one press.
- **The listing.** Whatever the directory or the desktop app's Plugins
  list needs to show the plugin, starting with the icon that `claude
  plugin validate --strict` asks for (`ICON_MISSING`: a square PNG,
  512–2048 px, made here, not someone else's art, AGENTS.md rule 7).
  If Nick says yes: the submission through the developer portal, and
  its steps in `docs/studio-plugins.md`, so every release repeats it.
- `shuyi-crew studio install` and `studio/README.md` describe the one
  step and nothing else. `docs/studio-plugins.md`, *Install and update*,
  says how updates arrive.

**Out (do not do):**
- Codex and Grok Build: 0048 and 0049 each install the same way, in
  their own harness's channel.
- Prebuilt `shuyi-crew` binaries, so that no Rust toolchain is needed.
  Today every project that uses Crew is a Rust project. A project that
  isn't needs a ticket of its own.
- Running this repository's own Studio from a worktree's code (a
  development loop). Today that is a copy into the session's mods
  folder, and it is not how users get Studio.
- Usage-based or paid anything (AGENTS.md rule 10).

## Implementation steps

1. Check Claude Code's plugin docs again on the day this starts: which
   manifest fields turn on auto-update, how a plugin pins or starts a
   companion program, how hooks resolve `${CLAUDE_PLUGIN_ROOT}`, and
   what the directory's submission asks for. Every vendor ships weekly
   (docs/studio-plugins.md).
2. Make the hooks fail quietly (the second *In* bullet), with a test
   that runs each hook with no `shuyi-crew` on `PATH`.
3. The band's install/update button and its run, with tests seeded at
   "missing", "older" and "same" versions on each surface.
4. Updates and the listing, following Nick's answer.
5. The README, the docs, the `studio install` line, and a changelog
   line.

## Acceptance criteria

- [ ] With the plugin installed and no `shuyi-crew` anywhere, opening a
      session in a repository with a `shuyi-crew.ron` shows the one
      button. One press installs `shuyi-crew` at the plugin's version,
      and the pane then draws the studio, with nothing else run by
      hand.
- [ ] With no `shuyi-crew`, no hook prints an error on an edit, a `git`
      command or a turn's end. In a repository without a
      `shuyi-crew.ron`, every hook still exits 0 and prints nothing
      (rule 6).
- [ ] With `shuyi-crew` older than the plugin, the band offers the
      update, and one press brings it level.
- [ ] `claude plugin validate --strict studio` passes with no warnings,
      the icon included.
- [ ] A new plugin version reaches an installed copy without
      `claude plugin update`: through the directory, or through this
      marketplace with auto-update on. Wherever that still needs the
      user to flip one switch, the band and the README say so in one
      line.
- [ ] `studio/README.md`'s *Install* is one step per surface.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `claude plugin test studio`: the button for "missing", "older" and
  "same"; a failed install's line; no button outside a project with a
  `shuyi-crew.ron`.
- A hook test (`cargo nextest`) that runs each settings hook with
  `shuyi-crew` absent from `PATH`, and checks that it exits 0 with no
  output.
- The test that holds the plugin's version equal to the crate's still
  passes, and now also covers the version the button installs.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
