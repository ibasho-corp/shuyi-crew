// What the pane reads, and the plain facts it draws from it. Every word
// the pane shows is the CLI's answer (the snapshot of `shuyi-crew status
// --pane --json`, schema `shuyi-crew/status-pane/v1`), the conductor's,
// or a fixed label of the pane's own: the mod counts and lays out, and
// holds no rule (ADR-0187 §6). It never draws a run's `item`, a key.

import type { Cap, Group, Run, RunState, Snapshot, Thread } from '../types'

export type { Cap, Group, Run, RunState, Snapshot, Thread }

/** The schema this mod reads. */
export const SCHEMA = 'shuyi-crew/status-pane/v1'

/**
 * The snapshot in `text`, `'unchanged'` for `--since`'s answer, or `null`
 * for anything else (another schema, broken JSON): the pane then keeps
 * what it drew.
 */
export function parseSnapshot(text: string): Snapshot | 'unchanged' | null {
  let value: unknown
  try {
    value = JSON.parse(text)
  } catch {
    return null
  }
  if (typeof value !== 'object' || value === null) return null
  const v = value as Record<string, unknown>
  if (typeof v.unchanged === 'string') return 'unchanged'
  if (v.schema !== SCHEMA || !Array.isArray(v.runs) || !Array.isArray(v.groups)) return null
  return v as unknown as Snapshot
}

/** Each state's colour, everywhere (docs/studio-plugins.md). */
export const COLOR: Record<RunState, string> = {
  working: '#378ADD',
  'needs-you': '#D85A30',
  waiting: '#EF9F27',
  snag: '#E24B4A',
  landed: '#B4B2A9',
  queued: '#5F5E5A',
}

/** The talking thread's colour: a dashed purple line. */
export const TALK = '#AFA9EC'

/** The states in the legend's order, with the legend's words. */
export const LEGEND: [RunState, string][] = [
  ['working', 'at work'],
  ['needs-you', 'needs you'],
  ['waiting', 'waiting'],
  ['snag', 'snag'],
  ['landed', 'landed'],
  ['queued', 'queued'],
]

/** How many runs are in each state. */
export function countStates(runs: readonly Run[]): Record<RunState, number> {
  const counts: Record<RunState, number> = {
    working: 0,
    'needs-you': 0,
    waiting: 0,
    snag: 0,
    landed: 0,
    queued: 0,
  }
  for (const run of runs) counts[run.state] += 1
  return counts
}

/**
 * How many things wait for the person: the runs that need them, or the
 * questions waiting, whichever the CLI counts more of.
 */
export function needsYou(snapshot: Snapshot): number {
  return Math.max(countStates(snapshot.runs)['needs-you'], snapshot.questions)
}

/** The band's words: "3 of 13 landed". */
export function landedLine(snapshot: Snapshot): string {
  return `${countStates(snapshot.runs).landed} of ${snapshot.runs.length} landed`
}

/** The cap's words beside today's goal. */
export function capLine(cap: Cap | null): string | null {
  if (cap === null) return null
  if (cap.bound === 'usage' && cap.why !== undefined && cap.why !== '') return cap.why
  return `Automatic, up to ${cap.cap} at once`
}

/** The level slider's four stops (3710's `direction`), in order. */
export const LEVELS: { word: string; label: string; color: string; means: string }[] = [
  { word: 'engineer', label: 'Engineer', color: '#378ADD', means: 'I ask you about code, design and feel.' },
  { word: 'designer', label: 'Designer', color: '#1D9E75', means: 'I ask about design and feel, never code.' },
  { word: 'director', label: 'Director', color: '#7F77DD', means: 'I ask only about feel and direction.' },
  { word: 'one-shot', label: 'One-shot', color: '#D85A30', means: "I don't ask. I decide and tell you after." },
]

/** The stop the snapshot's level names, or -1 while none is set. */
export function levelIndex(level: string | null): number {
  if (level === null) return -1
  return LEVELS.findIndex(stop => stop.word === level.toLowerCase())
}

/** A group's name as the pane draws it: the items in no group are "Other". */
export function groupName(name: string | null): string {
  return name ?? 'Other'
}

/** How a run is named to the person: its title, else its group's name. */
export function runName(run: Run): string {
  return run.title ?? groupName(run.group)
}

/** The sentence a thread button puts in the chat (the spike's finding). */
export function threadAsk(run: Run | undefined): string {
  return `open the session of ${groupName(run?.group ?? null)}`
}

/**
 * A thread button's label: who is talking, and what a press does. The
 * snapshot names runs, not sessions, so the press asks the chat to open
 * the other run's session (the spike, 2026-12-17).
 */
export function threadLabel(a: Run | undefined, b: Run | undefined): string {
  const [one, other] = [groupName(a?.group ?? null), groupName(b?.group ?? null)]
  return `${one} is talking with ${other}: ask the chat to open ${other}'s session`
}

/** A group's counts in words, the zero ones left out. */
export function groupCounts(group: Group): string {
  const parts: string[] = []
  const next = group.ready + group.waiting
  if (next > 0) parts.push(`${next} next`)
  if (group.running > 0) parts.push(`${group.running} at work`)
  if (group.landed > 0) parts.push(`${group.landed} landed`)
  return parts.length === 0 ? 'nothing yet' : parts.join(', ')
}

/** "0.3.1" as [0, 3, 1]; a part that isn't a number reads as 0. */
function parts(version: string): number[] {
  return version.split('.').map(part => Number.parseInt(part, 10) || 0)
}

/** The version in `shuyi-crew --version`'s line, or null. */
export function crewVersion(line: string): string | null {
  const found = /(\d+\.\d+\.\d+)/.exec(line)
  return found?.[1] ?? null
}

/** Whether version `a` is older than `b`. */
export function isOlder(a: string, b: string): boolean {
  const [x, y] = [parts(a), parts(b)]
  for (let i = 0; i < Math.max(x.length, y.length); i += 1) {
    const [p, q] = [x[i] ?? 0, y[i] ?? 0]
    if (p !== q) return p < q
  }
  return false
}

/** The words in an edit's refusal that say the CLI refused it (claim.rs). */
export const REFUSED = 'needs what another run holds'

/** The tools an edit's check guards (the hooks file's matcher). */
export const EDIT_TOOLS = ['Edit', 'Write', 'MultiEdit', 'NotebookEdit']
