---
id: "0247"
title: "One command makes a demo copy of Studio under a name of its own and checks that it starts, so a live run never fails on its copy"
type: infra
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0247 — A checked demo copy of Studio

## Context

A live run of a Studio that isn't released needs a copy of `studio/` in the
demo project's `.claude/skills/`. Claude Code loads no project copy that has
an installed plugin's name, so the copy needs a name of its own, and so
does each value the mod keeps (`$.state` names its plugin).

0238's first live run in the desktop app (2026-12-27) failed only because
a refresh by hand copied three files over without that name: the mod's
`session.start` was refused ("state.set: denied: shuyi-studio owns that
value and only its owner writes it"), which only a debug log shows, and the
mod did nothing. It cost Nick a whole run. The mended copy worked in the
second. Later tickets need live runs too (0226, 0244).

## Nick input

None.

## Scope

**Touches:** `xtask/src/main.rs`, `xtask/src/demo.rs`, `xtask/tests/demo.rs`, `docs/studio-plugins.md`

**In:**
- `cargo xtask demo-studio <project>`: copies `studio/` to
  `<project>/.claude/skills/shuyi-studio-demo/`, whole, replacing the last
  copy, with the plugin's name changed in the manifests and wherever the
  mod names its own plugin, and nowhere else (the first copy's rename also
  changed a build folder's name, which needs none).
- It fails, naming the file and line, when the copy still names
  `shuyi-studio` as the owner of a value.
- Where `claude` is on the path, it starts one session in the project with
  a debug log and says whether the mod's `session.start` was refused; else
  it says that this wasn't checked.

**Out (do not do):**
- Making the demo's repository, tickets or course.
- A change to Studio itself.

## Implementation steps

1. The copy and its check over the text.
2. The session, and how to read its log.

## Acceptance criteria

- [ ] A copy made by the command starts in a scratch project beside the
      installed Studio (the notes say how it was seen).
- [ ] A copy with one value left under the old name fails the check (a
      test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/demo.rs`: the names changed, those left alone, the refusal.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
