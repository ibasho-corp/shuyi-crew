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
// ticket 0143): there the auto-compact window alone compacts the chat,
// or the user's own `/compact`, which the band then asks for (ticket
// 0190). That `/compact` ends no turn and leaves `$.session.usage()` at
// the old size until the next answer (seen in a `claude -p` session,
// Claude Code 2.1.353, 2026-12-23), so the mod hears of a compaction by
// `session.compact` itself, never by the size alone.

/** The conductor's compaction point, in tokens: its one place (docs/course.md). */
export const CONDUCTOR_COMPACT_TOKENS = 400_000

/** What the summary keeps, as typed after `/compact`. */
export const COMPACT_INSTRUCTIONS =
  "Keep the course's state as `shuyi-crew status` gives it back, the user's last message and what it asks, and the last event handled (`E<n>`). Drop command output and hand-backs already acted on."

/** What the band says when the mod's call can't shorten the chat (0190). */
export const LONG_CHAT_LINE = `This chat is past ${CONDUCTOR_COMPACT_TOKENS / 1000}K tokens. Type /compact to shorten it.`

/** How many turns' ends in a row the call fails before the band says so, where it is there at all. */
export const COMPACT_FAILURES = 2

/**
 * Whether the band asks for `/compact`: at once where the call isn't
 * available (`error`, as the desktop app refuses it: "not available in a
 * headless (-p / SDK) session yet"), else once it failed at
 * `COMPACT_FAILURES` turns' ends in a row, this one counted.
 */
export function asksForCompact(error: string, failures: number): boolean {
  return /\bnot available\b/i.test(error) || failures >= COMPACT_FAILURES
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
// the mod runs `/compact` itself (`$.command.run`), which that same refusal
// names as the way: seen in a `claude -p` session, Claude Code 2.1.353,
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
