// The conductor's compaction point (ticket 0122). Claude Code compacts a
// session at its auto-compact window: `auto` is 400K tokens on today's 1M
// models, but a user who kept 1M (`/autocompact 1M`), a resumed chat past
// 400K or an older Claude Code runs the conductor to 1M. Every control
// Claude Code offers for the window (`/autocompact`, `autoCompactWindow`,
// `--autocompact`, `CLAUDE_CODE_AUTO_COMPACT_WINDOW`,
// `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE`) is a setting of the session or the
// user, which its sub-agents inherit (its model-config, env-vars and
// sub-agents docs, 2026-12-20): a worker launched as one would compact
// there too. So the mod compacts the conductor's main loop itself: a
// session that ran the `conduct` skill, at the end of a turn of its own
// (no `agentId`), once its context holds `CONDUCTOR_COMPACT_TOKENS`.
// `$.session.compact()` is `/compact`'s call, on the main conversation
// alone: a sub-agent's or another session's context is never touched.
// The Claude desktop app refuses that call today ("not available in a
// headless (-p / SDK) session yet", Claude Code 2.1.354, 2026-12-22,
// ticket 0143) and names `/compact` as the way, so there the mod runs that
// command with the same instructions (`$.command.run`, ticket 0244). It
// ends no turn and leaves `$.session.usage()` at the old size until the
// next answer, and one a hook blocks throws nothing (seen in `claude -p`
// sessions, Claude Code 2.1.353, 2026-12-23 and 28), so the mod hears of a
// compaction by `session.compact` itself, never by the size or the
// command's answer.
//
// In a course whose workers are chats of their own the mod runs no
// `/compact`: Claude Code reports it to the app as a turn of its own, the
// plugin's, and the app starts chats only on a turn of the user's or on its
// own notice right after one (docs/course.md). There the mod lowers this
// session's window instead, and Claude Code compacts inside the turn under
// way, before its next request, so no turn is added (seen in `claude -p`
// sessions, Claude Code 2.1.358, 2026-12-30). `$.env.set` sets the variable
// for this process alone, while the course is one of chats: the workers are
// other processes, and such a conductor starts no sub-agent. Where that
// fails too, the band asks the user to type `/compact` (ticket 0190).

/** The conductor's compaction point, in tokens: its one place (docs/course.md). */
export const CONDUCTOR_COMPACT_TOKENS = 400_000

/** What the summary keeps, as typed after `/compact`. */
export const COMPACT_INSTRUCTIONS =
  "Keep the course's state as `shuyi-crew status` gives it back, the user's last message and what it asks, and the last event handled (`E<n>`). Drop command output and hand-backs already acted on."

/** What the summary keeps too where the workers are chats: the rules under which the app starts the next one (0244). */
export const CHATS_INSTRUCTIONS =
  "Keep each chat you started whose handle isn't recorded yet. This course's workers are chats of their own: say that the conduct skill's references/chats.md is read again before the next step, and that nothing runs in the background."

/** The most tokens Claude Code's window may hold in a course of chats: it compacts a little before, near 367K (0244). */
export const CHATS_WINDOW = CONDUCTOR_COMPACT_TOKENS

/** What the summary of Claude Code's own compaction keeps, in the conductor's chat. */
export function ownInstructions(hasChats: boolean): string {
  return hasChats ? `${COMPACT_INSTRUCTIONS} ${CHATS_INSTRUCTIONS}` : COMPACT_INSTRUCTIONS
}

/** What the band says when the mod can't shorten the chat (0190). */
export const LONG_CHAT_LINE = `This chat is past ${CONDUCTOR_COMPACT_TOKENS / 1000}K tokens. Type /compact to shorten it.`

/** How many turns' ends in a row the compaction fails before the band says so, where it is there at all. */
export const COMPACT_FAILURES = 2

/** Whether `error` says the call isn't there at all, as the desktop app refuses it: "not available in a headless (-p / SDK) session yet". */
export function isUnavailable(error: string): boolean {
  return /\bnot available\b/i.test(error)
}

/**
 * Whether the band asks for `/compact`: at once where the mod has no way
 * to compact (the call isn't available and the command wasn't run), else
 * once it failed at `COMPACT_FAILURES` turns' ends in a row, this one
 * counted.
 */
export function asksForCompact(error: string, failures: number): boolean {
  return isUnavailable(error) || failures >= COMPACT_FAILURES
}

/** Whether `skill`, as `skill.prompt` names it, is the conduct skill (the plugin's or the project's). */
export function isConductSkill(skill: string): boolean {
  return skill === 'conduct' || skill.endsWith(':conduct')
}

/**
 * Whether a turn's end compacts: the conductor's (`isConductor`) main loop
 * (`agentId` absent: a sub-agent's turn never compacts the chat), its
 * context at `tokens`, at or past the point.
 */
export function compactsNow(isConductor: boolean, agentId: string | undefined, tokens: number | undefined): boolean {
  return isConductor && agentId === undefined && (tokens ?? 0) >= CONDUCTOR_COMPACT_TOKENS
}

// Between two items (ticket 0238), the chat of a worker that took the
// course's next item is compacted at Crew's word and told to go on. Here
// the mod runs `/compact` too: seen in a `claude -p` session, Claude Code 2.1.353,
// 2026-12-26, 5 to 6 seconds each. Crew writes what the summary keeps and
// the words the chat goes on with; they are submitted as the plugin's own,
// never as the person's.

/** The tools whose command may ask Crew for a chat's next item. */
export const SHELL_TOOLS: readonly string[] = ['Bash', 'PowerShell']

/** The item a command asks Crew the next one after, if it does. */
export function asksForNext(command: unknown): string | null {
  return /(?:^|[\s;&|(])shuyi-crew\s+next\s+([0-9A-Za-z][\w.-]*)(?!.*--go-on)/.exec(String(command ?? ''))?.[1] ?? null
}

/** What Crew says of a chat that took an item: what its compaction keeps, and how it goes on. */
export type GoesOn = { compact: string; prompt: string }

/** `shuyi-crew next <item> --go-on`'s answer, null when it has none. */
export function goesOn(stdout: string): GoesOn | null {
  if (stdout.trim() === '') return null
  const said = JSON.parse(stdout) as Partial<GoesOn> & { schema?: string }
  if (said.schema !== 'shuyi-crew/next/v1' || !said.compact || !said.prompt) return null
  return { compact: said.compact, prompt: said.prompt }
}
