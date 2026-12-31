---
id: "0300"
title: "Auto-fix is on for each pull request a chat opens, turned on by Studio and by no agent"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0300 — Auto-fix is on for each pull request a chat opens, turned on by Studio and by no agent

## Context

**Fifth of 0296 to 0304 by harm to Nick:** with Auto-fix off, a failed check
or a review reaches no chat, and he has to send one.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists.** Nick wants Auto-fix on for every pull request. The desktop
app's own default for it sometimes doesn't apply, so his personal instructions
have each agent read the pull request's status and turn it on, and the
worker's brief says the same. Nothing notices when an agent doesn't.

**Known:** the mod hears each tool call (`tool.call` in `register.tsx`), and a
mod's `$.tool.call` reaches some of the app's tools (`preview_start`,
`open_session_in`; `docs/research/3721-harness-plugins.md`). **Not known:**
whether the app lets a mod bind a pull request and turn on Auto-fix.

**Whose pull request.** In a sub-agent those tools act on the main chat's
session (0097). So a worker that is a sub-agent has its pull request followed
by the course's watcher, and 0297 has its failures fixed. This ticket is for
the chat whose session opened the pull request.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/autofix.ts`, `studio/hooks/claude-code.json`, `studio/tests/autofix.test.tsx`, `studio/types/index.d.ts`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/hook.rs`, `studio/skills/conduct/references/worker-brief.md`, `xtask/tests/skills.rs`, `docs/studio-hooks.md`, `changelog/0300.md`

**In:**
- **When a chat's own call opened a pull request** (not a sub-agent's), Studio
  reads its status, binds it to the chat if it isn't, and turns on Auto-fix
  and the answering of comments where they are off.
- **If the app refuses a mod that**, the `Stop` hook of that chat holds the
  turn once for each pull request, giving the calls to make with its address.
  A hook on the app's own tool notes that it was done, so a chat that did it
  is never held.
- **Never auto-merge**, by either way.
- **Never against the user:** once turned on, a pull request on which they turn
  it off isn't touched again.
- **Fails open** (`AGENTS.md` rule 6): no app tool, another harness or a
  repository without a `shuyi-crew.ron` does nothing and says nothing.
- The brief's lines on reading the status and turning it on go.

**Out (do not do):**
- Nick's own instructions file. The completion notes tell him which paragraph
  he can delete once this works.
- A pull request a sub-agent opened, and one opened on the website.
- Any change of what Studio draws.

## Implementation steps

1. **First, find out** with a throwaway mod on a scratch pull request: does
   `$.tool.call` of `mcp__ccd_pr__get_status`, `bind_pr` and `set_monitor`
   answer, and with what `consent`? Write it down in
   `docs/research/3721-harness-plugins.md`'s table. Build only the way that
   works.
2. The address of the new pull request, from the result of the call.

## Acceptance criteria

- [ ] **With a chat that never calls those tools by itself**, a pull request it
      opened has Auto-fix on, by the mod; or, on the second way, its turn is
      held with the calls until it has (a test; and once in the real app, in
      the notes).
- [ ] One that has it on already gets no call.
- [ ] A sub-agent's pull request, a failed `gh pr create` and one the user
      turned off get none.
- [ ] Nothing turns on auto-merge (a test on every call made).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `studio/tests/autofix.test.tsx` or
  `crates/shuyi-crew/tests/hook.rs`, by the way chosen.

**Guard (planned):** the first.

**Estimated size:** small to medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
