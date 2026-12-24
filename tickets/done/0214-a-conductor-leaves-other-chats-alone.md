---
id: "0214"
title: "A conductor messages, holds, resumes and reports on only the runs it started or its course holds, and leaves the user's other chats alone"
type: infra
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0214 — A conductor leaves other chats alone

## Context

A standing rule Nick gave in the main chat on 2026-12-24, after its
conductor had messaged a chat of another project, which it had not
started, to hold its builds and later to resume them: "I don't super
like this behavior, ur trying to babysit all the chats rather than just
the ones directly nested / orchestrated by you, that's not the purpose
of crew."

**The rule.** A conductor messages, holds, resumes and reports on only
the runs and sessions it started or that its course holds. Another chat
of the user's, on this or another project, is left alone, even when it
shares the machine. If something there matters to the user's request, the
conductor tells the user, who decides.

**Where it goes** (`AGENTS.md` rule 2; 0135). Guarded text in the conduct
skill, which every project's conductor reads:

- No program of Crew or Studio reaches such a chat today (read on
  2026-12-24, `de14cc5c`): a course run's `announce` takes its peers from
  the course's open starts, the watcher keeps to the course's branches
  (`ours` in `watch.rs`, 0121), and Studio's skill names no other chat to
  message. The conductor did it on its own with the harness's messaging,
  so there is nothing in the code to correct.
- A hook or a mod that refuses the message would also refuse the one the
  user asked for, as neither can tell the two apart.

The skill says which runs not to message (0205) and not to babysit a
waiting worker (0076), but nothing about chats outside the course.

**One message stays:** the `[shuyi-landed]` line of 0175. It goes only to
sessions the landed item's pull request names, in its `Waited on by:`
line (they asked to be told) or its `Coordinated: told` lines (its
worker told them), and a session that waits would hang without it.

## Nick input

`None.` The rule is Nick's, above.

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `xtask/tests/skills.rs`, `changelog/0214.md`

**In:**
- One short paragraph in the conduct skill, near the top with the
  conductor's role (*You only start tracks*), stating the rule in the
  user's terms: whom the conductor messages, holds, resumes and reports
  on; that any other chat is left alone, sharing the machine included;
  that what matters there is told to the user, who decides; and the two
  exceptions, a message the user asks for and the `[shuyi-landed]` line
  of step 6.
- Its phrases in `xtask/tests/skills.rs` (`PHRASES`), under a reason of
  their own naming 0214, and a line in the file's opening list.
- `changelog/0214.md`, under Shuyi Studio.

**Out (do not do):**
- A hook, a mod or a check in the CLI.
- Any change to `announce`, the watcher, the pane or who gets
  `[shuyi-landed]`.
- The announce step: a session the user started still tells the sessions
  of its own repository, as before.

## Implementation steps

1. Write the paragraph. Suggested: "**Only your own runs** (ticket
   0214): you message, hold, resume and report on only the runs and
   sessions you started or your course holds. Another chat of the
   user's, on this or another project, is left alone, even when it
   shares the machine; if something there matters to the user's request,
   tell the user, who decides. Two messages may still go out: one the
   user asks for, and the `[shuyi-landed]` line of step 6."
2. Add the phrases and the removal test, shaped as 0205's
   (`a_rule_of_0205_removed_is_named_with_its_file_and_the_ticket`).
3. Write the changelog entry.

## Acceptance criteria

- [x] The conduct skill states the rule, what to do instead (tell the
      user, who decides) and the two exceptions, and no other line of the
      skill or its references contradicts it.
- [x] Removing the rule, or its "tell the user" half, from the skill
      fails `xtask/tests/skills.rs`, naming the file and 0214.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `the_skills_keep_the_rules_tickets_rest_on` with the new phrases, and
  the removal test of step 2.

## Completion notes

The conduct skill has the paragraph *Only your own runs*, right after *You
only start tracks*, in the words the ticket suggested. `xtask/tests/skills.rs`
keeps it as three phrases (the rule, the "tell the user" half, the two
exceptions), and the changelog entry is in `changelog/0214.md`.

No other line of the skill or its references contradicts it: each message
they name goes to a run of the course, and the `[shuyi-landed]` line of
step 6 is the exception the paragraph names.

The whole suite of `AGENTS.md` rule 9 passed here on the start commit,
with the skill's paragraph added while it ran. On the finished change:
the format check, clippy, xtask's tests and the ticket lint; CI runs the
rest.

Coordinated: told 0209 (`a0752ce184c421b03`) before the first edit
Coordinated: told 0134 (`a486d0dccbcf811a5`) before the first commit of
the item's files: it had no handle at the first announce
Coordinated: 0134 agreed that 0214 owns `studio/skills/conduct/SKILL.md`
and `xtask/tests/skills.rs` and lands first; 0134 writes against them and
lands second, a draft until then

Guard: `a_rule_of_0214_removed_is_named_with_its_file_and_the_ticket` and
the phrases of 0214 in `xtask/tests/skills.rs`.

Follow-ups: none
