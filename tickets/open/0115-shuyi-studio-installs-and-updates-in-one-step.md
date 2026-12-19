---
id: "0115"
title: Shuyi Studio installs in one step from our own marketplace, keeps itself and its shuyi-crew up to date, and every page says the same
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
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
   install` again by hand.
4. **The pages contradict each other.** Studio's README, its code and
   `docs/studio-plugins.md` say `shuyi-crew` must be installed on
   `PATH`. `AGENTS.md` (*Environment*), the `work-ticket` skill and the
   `conduct` skill say to run it only as `cargo xtask crew --run`,
   "never a global install". `conduct` ships inside the plugin to
   other projects, and there is no `cargo xtask crew` in those
   projects. Loading Studio in this repository meant breaking that
   rule, by hand (2026-12-19).

**Nick's decision (2026-12-19):** "I'd rather it be vended by us for
now but make it as low friction as we can, with no contradictory skill
vs memory vs code." Studio stays in this repository's own marketplace,
and isn't submitted to Anthropic's plugin directory. Make the install
as low-friction as that marketplace allows. Every skill, doc, README,
memory and line of code tells one story about how Studio and
`shuyi-crew` are installed, updated and run.

Builds on 0044 (`shuyi-crew studio install`, the line per harness),
0046 (the plugin), 0108 (the mod passes the checker) and 0073 (the
release, which this now blocks).

## Nick input

None. The channel was decided on 2026-12-19, in *Context*.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/hooks/claude-code.json`, `studio/.claude-plugin/plugin.json`, `studio/README.md`, `studio/skills/conduct/SKILL.md`, `studio/tests/pane.test.tsx`, `.claude-plugin/marketplace.json`, `.claude/skills/work-ticket/SKILL.md`, `AGENTS.md`, `crates/shuyi-crew/src/studio.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/README.md`, `shuyi-crew.ron`, `docs/studio-plugins.md`, `docs/studio-hooks.md`, `docs/shuyi-crew-ron.md`, `xtask/src/*.rs`, `CHANGELOG.md`

**In:**
- **One install.** Adding this repository's marketplace and installing
  the plugin is the whole install: one action from the desktop app's
  Plugins, or one line in a terminal. If Claude Code offers a single
  link or command that adds the marketplace and installs the plugin
  together, use it. `shuyi-studio` then gets `shuyi-crew` by itself.
  The plugin names the `shuyi-crew` version it needs, the one it ships
  with (the versions already move together). On `session.start`, in a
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
  `shuyi-crew` isn't found), as long as AGENTS.md rule 6 still holds
  and the rails still run under the mods guard (docs/studio-plugins.md,
  *Three parts*).
- **Updates by themselves.** A new plugin version reaches users through
  this marketplace, with auto-update on wherever the marketplace's or
  the plugin's manifest can ask for it. Where Claude Code leaves that
  switch to the user, the band asks once, with a button if Claude Code
  lets a mod flip it and otherwise with the one line that says where
  the switch is. The README says the same. Once the plugin has moved,
  the bullet above brings `shuyi-crew` up to the plugin's version with
  the same one press.
- **One way to run `shuyi-crew`, everywhere.** Skills, hooks and the
  mod all run plain `shuyi-crew <args>`. A project that develops Shuyi
  Crew itself (this repository) says in its own `shuyi-crew.ron` that
  `shuyi-crew` runs from its checkout (a new optional field; it names
  something like `cargo xtask crew` or the built binary's path, and the
  implementer settles which). The installed `shuyi-crew` reads that
  field and hands the call to the checkout's build, so each worktree
  still runs the code it is changing. It must stay within the hooks'
  timeouts: no build on the edit hook's 5 s path, and when the
  checkout's build is missing or stale, the hook says so in one line
  rather than waiting on it. `AGENTS.md` (*Environment*), `work-ticket`
  and `conduct` then say only "run `shuyi-crew`", and the "never a
  global install" rule goes away, because the installed program always
  hands this repository's calls to its own build.
- **Nothing contradicts.** Every place that says how Studio or
  `shuyi-crew` is installed, updated or run tells the same story:
  `studio/README.md`, `crates/shuyi-crew/README.md`,
  `docs/studio-plugins.md`, `docs/studio-hooks.md`, `AGENTS.md`, both
  skills, the mod's band lines, `shuyi-crew studio install`, and this
  repository's Claude memory. A guard holds it (AGENTS.md rule 14): a
  `cargo xtask` check, run by `ticket-lint` or by a check of its own in
  rule 9, finds each install, update and run instruction in those files
  and fails on one that differs from the source of truth in
  `crates/shuyi-crew/src/studio.rs`. It also fails on the old phrasings
  ("must be on `PATH`", "never a global install", `claude plugin update
  shuyi-studio` as a step). The memory lives outside the repository,
  so the implementer checks it by hand and records that in the
  completion notes.
- **The listing.** An icon, so that `claude plugin validate --strict`
  passes with no warnings (`ICON_MISSING`: a square PNG, 512–2048 px,
  made here, not someone else's art, AGENTS.md rule 7), and whatever
  else the desktop app's Plugins list needs to show the plugin well.

**Out (do not do):**
- Submitting to Anthropic's plugin directory (Nick, 2026-12-19: not for
  now). A later ticket can, if he changes his mind.
- Codex and Grok Build: 0048 and 0049 each install the same way, in
  their own harness's channel, under the same guard.
- Prebuilt `shuyi-crew` binaries, so that no Rust toolchain is needed.
  Today every project that uses Crew is a Rust project. A project that
  isn't needs a ticket of its own.
- Hot-reloading the mod from a worktree's `studio/` while developing
  it. Today that is a copy into the session's mods folder, and it is
  not how users get Studio.
- Usage-based or paid anything (AGENTS.md rule 10).

## Implementation steps

1. Check Claude Code's plugin docs again on the day this starts: how a
   marketplace or plugin turns on auto-update, whether one link adds a
   marketplace and installs from it, whether a mod can flip
   auto-update, how hooks resolve `${CLAUDE_PLUGIN_ROOT}`. Every vendor
   ships weekly (docs/studio-plugins.md).
2. The `shuyi-crew.ron` field and the hand-off, with tests, then change
   `AGENTS.md` and the skills over to plain `shuyi-crew`. This comes
   first because the guard's source of truth depends on it.
3. Make the hooks fail quietly when `shuyi-crew` is missing, with a
   test.
4. The band's install/update button and its run, then auto-update.
5. The agreement guard, then fix every place it flags.
6. The icon, the README, the docs, and a changelog line.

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
- [ ] A new plugin version reaches an installed copy without
      `claude plugin update`, or, where Claude Code leaves auto-update
      to the user, after one switch that the band asks for once.
- [ ] In this repository, `shuyi-crew <args>` from `PATH` runs the
      worktree's own build, and a test shows that a change in the
      worktree is what runs.
- [ ] The agreement guard passes, and fails on a planted copy of each
      old phrasing.
- [ ] `claude plugin validate --strict studio` passes with no warnings.
- [ ] `studio/README.md`'s *Install* is one step per surface.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `claude plugin test studio`: the button for "missing", "older" and
  "same"; a failed install's line; the auto-update ask, once; no
  button outside a project with a `shuyi-crew.ron`.
- A hook test (`cargo nextest`) that runs each settings hook with
  `shuyi-crew` absent from `PATH`, and checks that it exits 0 with no
  output.
- A test of the hand-off: an installed `shuyi-crew` in a repository
  whose `shuyi-crew.ron` names its checkout's build runs that build;
  without the field it runs itself.
- The agreement guard's own tests, one per phrasing it refuses.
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
