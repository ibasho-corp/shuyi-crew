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

/**
 * Whether a session is at work on `run` (0089): the snapshot's `at_work`,
 * read as yes from a CLI before it, which drew every piece as a person.
 */
export function atWork(run: Run): boolean {
  return run.at_work !== false
}

/**
 * The words a press on a snag's empty desk drafts in the prompt box
 * (0089): no session is at work on it to open. Named by its title, else
 * its group, never its id.
 */
export function snagDraft(run: Run): string {
  return `What went wrong with ${runName(run)}?`
}

/**
 * Why a press on a desk opened nothing (0186), as the pane's line under
 * the map: no worker is at work on it; one is, but its session was never
 * recorded; or it was, and the app no longer lists it or refused to open
 * it. Names the piece by its title, else its group, never an id.
 */
export function whyClosed(run: Run): string {
  const name = runName(run)
  if (!atWork(run)) return `${name}: no worker is at work on it right now, so nothing opens.`
  if (!hasSession(run)) return `${name}: a worker is at work on it, but its session wasn't recorded, so it can't be opened from here.`
  return `${name}: its worker can't be opened, as the app no longer lists its session or refused to open it.`
}

/** Whether the snapshot names the session of `run`'s worker (0086). */
export function hasSession(run: Run): boolean {
  return typeof run.session === 'string' && run.session !== ''
}

/**
 * Whether the piece `item` reads otherwise in `now` than in `before`
 * (0186): the line a press on it left then says nothing true any more.
 */
export function hasChanged(item: string, before: Snapshot | null, now: Snapshot): boolean {
  const of = (snapshot: Snapshot | null) => JSON.stringify(snapshot?.runs.find(run => run.item === item) ?? null)
  return of(before) !== of(now)
}

/**
 * Whether the board holds a piece (0110): the studio is the conductor's
 * view, and the CLI answers an empty board while no course is in force.
 * The band, which only counts pieces, draws nothing until then.
 */
export function hasPieces(snapshot: Snapshot): boolean {
  return snapshot.runs.length > 0
}

/** The band's words: "3 of 13 landed". */
export function landedLine(snapshot: Snapshot): string {
  return `${countStates(snapshot.runs).landed} of ${snapshot.runs.length} landed`
}

/** The cap's words beside today's goal. */
export function capLine(cap: Cap | null): string | null {
  if (cap === null) return null
  if (cap.bound === 'usage' && cap.why !== undefined && cap.why !== '') return cap.why
  if (cap.bound === 'agents') return `Up to ${cap.cap} at once, as you asked`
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

/**
 * The level a project reads with none set: director, its recommended
 * level (3710's acceptance: "A `shuyi-crew.ron` with no `control` reads
 * as `director`"). The slider shows it, marked as the default (0099).
 */
export const DEFAULT_LEVEL = 'director'

/** The level in force: the stop set, else the default, and whether it is the default. */
export function levelInForce(level: string | null): { index: number; isDefault: boolean } {
  const set = levelIndex(level)
  if (set !== -1) return { index: set, isDefault: false }
  return { index: levelIndex(DEFAULT_LEVEL), isDefault: true }
}

/** The line under the slider: what the level in force asks, and, for the default, how to change it. */
export function levelLine(level: string | null): string {
  const { index, isDefault } = levelInForce(level)
  const stop = LEVELS[index]!
  if (!isDefault) return stop.means
  return `${stop.label} is the default until you set a level: ${stop.means} Press another stop to change it.`
}

/** A group's name as the pane draws it: the items in no group are "Other". */
export function groupName(name: string | null): string {
  return name ?? 'Other'
}

/** How a run is named to the person: its title, else its group's name. */
export function runName(run: Run): string {
  return run.title ?? groupName(run.group)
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

/**
 * What the band offers for `shuyi-crew` (0115): to install it where it
 * can't run, to update it where it is older than this plugin, else nothing.
 */
export function crewNeed(canRun: boolean, crew: string | null, plugin: string | null): 'install' | 'update' | null {
  if (!canRun) return 'install'
  if (crew !== null && plugin !== null && isOlder(crew, plugin)) return 'update'
  return null
}

/** The one command the band's press runs (0115): `shuyi-crew` at this plugin's version, as its lockfile pins it. */
export function installArgv(version: string | null): string[] {
  return version === null
    ? ['cargo', 'install', 'shuyi-crew', '--locked']
    : ['cargo', 'install', 'shuyi-crew', '--version', version, '--locked']
}

/** The last line of `text` with anything on it, trimmed; '' for none. */
export function lastLine(text: string): string {
  const lines = text
    .split(/\r\n|\r|\n/)
    .map(l => l.trim())
    .filter(l => l !== '')
  return lines[lines.length - 1] ?? ''
}

/** The marketplace Shuyi Studio is installed from (`.claude-plugin/marketplace.json`'s name). */
export const MARKETPLACE = 'shuyi-crew'

/**
 * Whether the band asks, once, for the marketplace's auto-update (0115):
 * only for a copy installed from a marketplace (a folder under Claude
 * Code's plugin cache), never where the settings already turn it on
 * (`extraKnownMarketplaces`, `autoUpdate`), and never again once answered.
 */
export function asksAutoUpdate(pluginRoot: string, known: unknown, isAnswered: boolean): boolean {
  if (isAnswered || !/[\\/]plugins[\\/]cache[\\/]/.test(pluginRoot)) return false
  const entry = (known as Record<string, { autoUpdate?: unknown } | undefined> | null | undefined)?.[MARKETPLACE]
  return entry?.autoUpdate !== true
}

/** Where the person turns auto-update on, in their words (0115). */
export const AUTO_UPDATE_WHERE = `/plugin, Marketplaces, ${MARKETPLACE}, Enable auto-update`

/** The words in an edit's refusal that say the CLI refused it (claim.rs). */
export const REFUSED = 'needs what another run holds'

/** The tools an edit's check guards (the hooks file's matcher). */
export const EDIT_TOOLS = ['Edit', 'Write', 'MultiEdit', 'NotebookEdit']
