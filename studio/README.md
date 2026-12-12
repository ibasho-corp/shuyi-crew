# Shuyi Studio

Shuyi Studio will be the mod that makes a harness the one pane for
Shuyi Crew's work: the plugins and hooks that show the plan, the runs in
flight, their claims and their questions, beside the chat. Claude's
desktop app and Claude Code come first, then Codex and Cursor. Its
plugin id will be `shuyi-studio`.

Nothing is here yet. Its research comes first: ticket 3721, moved here
from Shuyi Engine. No plugin manifest or hook is written before it.

**It fails open.** In a repository without a `shuyi-crew.ron`, every
hook of the mod exits 0 and does nothing, so a broken mod can never
stall a session on another project (`AGENTS.md`, rule 6).

It lives in this folder for now, and moves to its own repository,
`ibasho-corp/shuyi-studio`, when its release cadence or its contributors
pull apart from Shuyi Crew's (ticket 0004, parked).
