---
name: write-ticket
description: Create a new ticket file in tickets/open/ from tickets/TEMPLATE.md — for follow-ups found while working, bugs, or new features. Use whenever work is found outside the current ticket's scope, or when Nick or a user reports a problem.
---

# Write a ticket

1. **Search first.** `grep -ril "<words>" tickets/` — a ticket that
   already covers it is amended, not duplicated.
2. **Number it**: one past the highest id in `tickets/open/` and
   `tickets/done/` (`tickets/README.md`, *Numbering*). The file is
   `tickets/open/NNNN-short-slug.md`.
3. **Copy `tickets/TEMPLATE.md`** and fill in every section:
   - **Context**: why, and the tickets it builds on (`engine#NNNN` for
     Shuyi Engine's, `game#NNNN` for the game's);
   - **Scope**: In and Out, concrete enough that a fresh session does
     only this;
   - **Implementation steps**, **Acceptance criteria** that can be
     checked, **Tests required**;
   - `blocked_by`: only what truly must land first. An `engine#` id is
     allowed; this repository is never a blocker in Shuyi Engine.
4. **A product question** (a name, a license, what goes public, what
   starts) is Nick's: `nick_input: decision`, and the question in
   *Nick input*. Technical questions are yours: decide them in the
   ticket.
5. **Keep to `AGENTS.md`**: no ticket plans an engine dependency, a parse
   of a project's own files, or a PR or an issue on another project.
6. Commit it alone as `Ticket NNNN: <title>`, or with the work that found
   it, named in that PR's `Follow-ups:` line.
