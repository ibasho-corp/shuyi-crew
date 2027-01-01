---
id: "0302"
title: "After a fix of Shuyi Crew merges, the main chat's own checkout and its build are the merged ones"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0302 — After a fix of Shuyi Crew merges, the main chat's own checkout and its build are the merged ones

## Context

**Seventh of 0296 to 0304 by harm to Nick:** a fix that merged goes on not
working in the very course that made it.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists.** In a project whose `shuyi-crew.ron` names `crew`, each
checkout runs its own build. The main chat's checkout stays at the commit it
has, however much lands. Nothing says that it is behind: the line on an old
build compares it with that checkout's own sources. On 2026-12-31 the main
chat merged `origin/main` into its branch by hand after each landing, and
built again. No skill says so.

0283 does the same for the chat's copy of Studio, and rebuilds nothing.
Together they have the main chat run what landed, whole. Either lands first.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/follow.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/tests/follow.rs`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `changelog/0302.md`

**In:**
- **After a landing that changed one of `crew.sources`**, or `studio/` where
  the build and Studio go together, `step` brings the checkout of the main
  chat to the main branch and runs `crew.build`: a fast-forward, else a merge
  git makes by itself.
- **It never touches work:** with an uncommitted change, a merge or rebase
  under way, no branch checked out, or a conflict, nothing is changed.
- **Then it says so, until it is so:** each step's answer has one line, that
  the main chat runs an older Shuyi Crew than what landed, why, and the
  command. It wakes the main chat once.
- **It holds nothing up:** the build runs beside the step, at a worker's share,
  one at a time. While it runs, the old build answers.
- **Nothing is pushed.**
- **Only the checkout the course was set in**, never a worker's worktree nor
  the user's main checkout.
- A project that names no `crew` sees no change.

**Out (do not do):**
- The chat's copy of Studio: 0283.
- An installed `shuyi-crew`: the user's, by Studio's button.

## Implementation steps

1. **First**, on Windows: can `crew.build` replace the program while a watcher
   runs from it? If not, say how `cargo xtask crew` gets past that today, and
   use the same.
2. The look, by the landing's paths, then the merge, then the build.

## Acceptance criteria

- [ ] **With a main chat that does nothing**, after a landing that changed a
      source the next `shuyi-crew` call there runs the merged build (a test
      with a stand-in build).
- [ ] An uncommitted change, a rebase under way and a conflict each leave the
      checkout byte for byte as it was, with the line; the line goes once the
      checkout is up to date.
- [ ] A landing that changed only tickets starts no build.
- [ ] A build that fails leaves the old one answering, with the line.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/follow.rs`.

**Guard (planned):** the first.

**Estimated size:** medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
