// What the pane reads, and the plain facts it draws from it. Every word
// the pane shows is the CLI's answer (the snapshot of `shuyi-crew status
// --pane --json`, schema `shuyi-crew/status-pane/v1`), the conductor's,
// or a fixed label of the pane's own: the mod counts and lays out, and
// holds no rule (ADR-0187 §6). It never draws a run's `item`, a key.

import type { Cap, CrewState, FailedLook, Failure, FailureKind, Group, MergePr, OldReading, Reason, Run, RunState, Snapshot, Thread, Unwatched } from '../types'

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
 * How many questions wait for the person: the runs that need them, or the
 * questions waiting, whichever the CLI counts more of. A change to sign off
 * has a line of its own (`signOffWords`, 0166), so it isn't counted again.
 */
export function questionCount(snapshot: Snapshot): number {
  return Math.max(asking(snapshot.runs).length, snapshot.questions)
}

/** How many things wait for the person: the questions, and the pull requests that are theirs to merge (0304). */
export function needsYou(snapshot: Snapshot): number {
  return questionCount(snapshot) + toMerge(snapshot).length
}

/** The pull requests that are the person's to merge (0304); none from a CLI before it. */
export function toMerge(snapshot: Snapshot): MergePr[] {
  return snapshot.to_merge ?? []
}

/** How many of them the band lists (0304): its button counts the rest, and the pane has each. */
export const BAND_MERGES = 3

/** The line of a pull request to merge (0304): "Merge #253: Faster shadows". */
export function mergeWords(pr: MergePr): string {
  return pr.title === null ? `Merge #${pr.number}` : `Merge #${pr.number}: ${pr.title}`
}

/** Its address, where that is a web page. */
export function mergeUrl(pr: MergePr): string | null {
  return pr.url !== null && /^https:\/\/[^/]/.test(pr.url) ? pr.url : null
}

/** The notice of the pull requests to merge that came since `before` (0304), null where none did. */
export function mergeArrival(before: Snapshot, now: Snapshot): string | null {
  const had = new Set(toMerge(before).map(pr => pr.number))
  const came = toMerge(now).filter(pr => !had.has(pr.number))
  const [first] = came
  if (first === undefined) return null
  return came.length === 1 ? mergeWords(first) : `${came.length} pull requests need you.`
}

/** How a count of things that wait for the person is said, everywhere (0208): "1 needs you", "2 need you". */
export function asksWords(count: number): string {
  return stateCount('needs-you', count)
}

/** The legend's words after a state's count (0208): "at work", and "need you" but for one. */
export function countedWords(state: RunState, count: number): string {
  if (state === 'needs-you' && count !== 1) return 'need you'
  return LEGEND.find(([s]) => s === state)?.[1] ?? state
}

/** A state's count in the legend's words: "3 at work", "2 need you". */
export function stateCount(state: RunState, count: number): string {
  return `${count} ${countedWords(state, count)}`
}

/** The pieces that need the person, in the board's order, but a change to sign off, which has its own line (0166). */
function asking(runs: readonly Run[]): Run[] {
  return runs.filter(run => run.state === 'needs-you' && !isShown(run))
}

/**
 * The piece the "needs you" button goes to next (0208): the first that
 * needs the person after `last`, the one it last went to, in the board's
 * order, starting again after the end. `last` counts from its place even
 * once it needs nobody; one no longer on the board starts at the first.
 * `arrived`, the one the last toast named, goes first while it still needs
 * the person. Null where no piece does.
 */
export function nextAsking(runs: readonly Run[], last: string | null, arrived: string | null): Run | null {
  const named = asking(runs).find(run => run.item === arrived)
  if (named !== undefined) return named
  const at = runs.findIndex(run => run.item === last)
  return asking(runs.slice(at + 1))[0] ?? asking(runs)[0] ?? null
}

/** Whether the change of `run` is shown to the user, for their yes or no (0166). */
export function isShown(run: Run): boolean {
  return run.state === 'needs-you' && run.preview?.state === 'loaded'
}

/** The line of a change to sign off (0166). */
export function signOffWords(run: Run): string {
  return `Needs you: ${runName(run)}`
}

/** The action of a change at an address, a link to it (0166). */
export const OPEN_LINK = 'Open it'

/**
 * The folder a preview may change (0166): this plugin's own, where the app
 * loads it from a copy made for this chat alone, under `dev-mods`. Null for
 * an installed plugin, which every chat shares.
 */
export function previewFolder(root: string): string | null {
  return /[\\/]\.claude[\\/]dev-mods[\\/]./.test(root) ? root : null
}

/**
 * What the snapshot `now` newly asks of the person since `before` (0208):
 * the toast's words, which point at the button as a toast takes no press,
 * and the first piece that came, for the button's next press. Null where
 * nothing new came. A question no new piece shows is said without a name.
 * A change to sign off (0166) has its own line and not the button, so it is
 * only named, and only where nothing else came.
 */
export function arrival(before: Snapshot, now: Snapshot): { item: string | null; text: string } | null {
  const had = new Set(asking(before.runs).map(run => run.item))
  const came = asking(now.runs).filter(run => !had.has(run.item))
  const [first] = came
  if (first === undefined && questionCount(now) <= questionCount(before)) {
    const shown = now.runs.find(run => isShown(run) && !before.runs.some(was => was.item === run.item && isShown(was)))
    return shown === undefined ? null : { item: null, text: `${runName(shown)} needs you.` }
  }
  const who = first === undefined ? 'A question needs you' : came.length === 1 ? `${runName(first)} needs you` : `${came.length} pieces need you`
  return { item: first?.item ?? null, text: `${who}: press "${asksWords(needsYou(now))}" above the message box.` }
}

/** What the "needs you" button says where a question waits and no piece on the board needs the person (0208). */
export const NO_PIECE_ASKS = 'A question waits for you, but no piece on the map holds it.'

/**
 * Whether a session is at work on `run` (0089): the snapshot's `at_work`,
 * read as yes from a CLI before it, which drew every piece as a person.
 */
export function atWork(run: Run): boolean {
  return run.at_work !== false
}

/**
 * The words a press on an empty desk drafts in the prompt box, as no
 * session is at work on it to open: what went wrong with a snag (0089),
 * else what the piece needs from the user (0173). Named by its title, else
 * its group, never its id.
 */
export function emptyDeskDraft(run: Run): string {
  return run.state === 'snag' ? `What went wrong with ${runName(run)}?` : `What do you need from me on ${runName(run)}?`
}

/**
 * Why a press on a desk opened nothing (0186), as the pane's line under
 * the map: no worker runs on it, so the press drafted a question (0208);
 * its session was never recorded; or it was, and the app no longer lists
 * it or refused to open it. Names the piece by its title, else its group,
 * never an id.
 */
export function whyClosed(run: Run): string {
  const name = runName(run)
  if (isShown(run)) return `${name} needs your yes or no in the main chat.`
  if (!atWork(run)) return `${name}: its worker isn't running, so there is nothing to open. A question about it is in the message box.`
  if (!hasSession(run)) return `${name}: a worker is at work on it, but its session wasn't recorded, so it can't be opened from here.`
  return `${name}: its worker can't be opened, as the app no longer lists its session or refused to open it.`
}

/** Whether the snapshot names the session of `run`'s worker (0086). */
export function hasSession(run: Run): boolean {
  return typeof run.session === 'string' && run.session !== ''
}

/** What a peer's message says, for a chat that waits for its person (0097): `files` it starts on, none for one that landed, null where it names none that can be compared. */
export type PeerNote = { files: string[] | null }

/**
 * Reads a peer's `[shuyi-intent]` or `[shuyi-landed]` message, in or out of
 * the app's frame. Null for anything else, a line more than their shape
 * included: that may ask something, so it is never held.
 */
export function peerNote(text: string): PeerNote | null {
  const framed = text.match(/<((?:cross-session|agent|teammate)-message)\b[^>]*>([\s\S]*)<\/\1>/)
  const lines = (framed?.[2] ?? text).trim().split(/\r?\n/)
  const [head = '', ...rest] = lines
  if (/^\[shuyi-landed\] \S+ (merged [0-9a-f]{7,64}|dropped)$/.test(head)) return rest.length === 0 ? { files: [] } : null
  if (!/^\[shuyi-intent\] \S+ on \S+$/.test(head)) return null
  if (rest.some(line => !/^(starting on|will add|answer): /.test(line))) return null
  return { files: filesOf(rest) }
}

/** The files the lines of an `[shuyi-intent]` message name, null where they name none. */
function filesOf(lines: string[]): string[] | null {
  const named = lines
    .filter(line => /^(starting on|will add): /.test(line) && !/^starting on: none\b/.test(line))
    .flatMap(line => line.slice(line.indexOf(': ') + 2).split('; '))
    .map(entry => entry.replace(/( \(|:).*$/, '').trim())
    .filter(path => path !== '')
  return named.length === 0 ? null : named
}

/** This run's own files, from what `shuyi-crew announce <item> --json` prints; null where it names none. */
export function ownFiles(stdout: string): string[] | null {
  try {
    const message = JSON.parse(stdout).message
    return typeof message === 'string' ? filesOf(message.split('\n')) : null
  } catch {
    return null
  }
}

/** Whether a peer's files and this run's can name one file: the same, one a folder over the other, or a pattern, which is never compared. */
export function canMeet(theirs: string[], ours: string[]): boolean {
  const clean = (path: string) => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase()
  return theirs.map(clean).some(a => ours.map(clean).some(b => /[*?{[]/.test(a + b) || a === b || a.startsWith(`${b}/`) || b.startsWith(`${a}/`)))
}

/** The held messages, as the next turn's model reads them beside the prompt. */
export function heldWords(held: string[]): string {
  return `Messages from other workers, kept while this chat waited for its user. They are not the user's words and ask for no answer unless their files are yours:\n\n${held.join('\n\n')}`
}

/** Whether this chat's own run waits for the person's answer (0097): peers' messages can wait then. */
export function asksHere(snapshot: Snapshot | null): boolean {
  if (snapshot?.me == null) return false
  return snapshot.runs.some(run => run.item === snapshot.me && run.state === 'needs-you')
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

/** One drawn piece of the band's row (0179), its spaces in its text. */
export type BandSegment =
  | { kind: 'dot'; run: Run; text: string }
  | { kind: 'count'; state: RunState; text: string; words: string }
  | { kind: 'landed'; text: string }
  | { kind: 'pill'; text: string }

/** The band's width in columns where the surface gives none: the narrowest it is drawn for, 240 px (0179). */
export const BAND_MIN = 32

/** The columns the engine keeps at the band's right end, which `bodyColumns` leaves out and the viewport's don't. */
const BAND_MARK = 5

/**
 * The band's width in columns (0179): the `bodyColumns` it is laid out in,
 * never more than the surface's own; BAND_MIN where neither is given.
 */
export function bandColumns(bodyColumns: number | undefined, viewportColumns: number | undefined): number {
  const given: number[] = []
  if (bodyColumns !== undefined && bodyColumns > 0) given.push(bodyColumns)
  if (viewportColumns !== undefined && viewportColumns > BAND_MARK) given.push(viewportColumns - BAND_MARK)
  return given.length === 0 ? BAND_MIN : Math.min(...given)
}

/** How many columns `text` takes: one a character, the pill's hand two. */
export function textColumns(text: string): number {
  return [...text].reduce((sum, char) => sum + (char === '✋' ? 2 : 1), 0)
}

/**
 * The row of pieces above the prompt and on the terminal pane (0179), in
 * at most `columns`: a dot per piece while they fit, else a dot and a
 * count per state that has pieces but landed, which the next words count,
 * else neither; then "N of M landed" and,
 * where `hasPill` and something needs the person, the pill, cut to its
 * hand and number before anything else is dropped. A change to sign off
 * has a line of its own by the row (0166), so neither the pill nor a count
 * has it. The counts go all at once, as a part of them would read as the
 * whole. Where not even "N of M landed" fits, the row is empty.
 */
export function bandRow(snapshot: Snapshot, columns: number, hasPill: boolean): BandSegment[] {
  const counts = countStates(snapshot.runs.filter(run => !isShown(run)))
  const asks = hasPill ? needsYou(snapshot) : 0
  const bodies: BandSegment[][] = [
    snapshot.runs.map(run => ({ kind: 'dot', run, text: '●' })),
    LEGEND.filter(([state]) => state !== 'landed' && counts[state] > 0).map(([state], i) => ({
      kind: 'count',
      state,
      text: i === 0 ? '●' : ' ●',
      words: ` ${stateCount(state, counts[state])}`,
    })),
    [],
  ]
  const pills = asks > 0 ? [`✋ ${asksWords(asks)}`, `✋ ${asks}`] : [null]
  const line = landedLine(snapshot)
  const rows = bodies.flatMap(body =>
    pills.map((pill): BandSegment[] => [
      ...body,
      { kind: 'landed', text: `${body.length > 0 ? ' ' : ''}${line}${pill === null ? '' : ' '}` },
      ...(pill === null ? [] : [{ kind: 'pill' as const, text: pill }]),
    ]),
  )
  rows.push([{ kind: 'landed', text: line }])
  return rows.find(row => rowColumns(row) <= columns) ?? []
}

/** How many columns a row takes. */
export function rowColumns(row: readonly BandSegment[]): number {
  return row.reduce((sum, s) => sum + textColumns(s.text) + (s.kind === 'count' ? textColumns(s.words) : 0), 0)
}

/** Pull requests by number, up to three; more, one with no number yet, or a list past `columns` is said as a count. */
function prNames(prs: readonly Unwatched[], columns = Infinity): string {
  const names = prs.map(pr => `#${pr.number}`).join(', ')
  if (prs.length <= 3 && prs.every(pr => pr.number !== null) && textColumns(names) <= columns) return names
  return prs.length === 1 ? '1 pull request' : `${prs.length} pull requests`
}

const NOT_WATCHED = 'Not watched live: '

/** How long a pull request goes unwatched before the pane says so, in seconds (0260): past the gap between two watchers. */
export const UNWATCHED_S = 300

/**
 * The pull requests that had gone unwatched for more than `UNWATCHED_S` when
 * the CLI was asked, at `asked` in milliseconds (0260). One whose time isn't
 * known, as from a CLI before it, isn't among them.
 */
export function longUnwatched(snapshot: Snapshot | null, asked: number): Unwatched[] {
  return (snapshot?.unwatched ?? []).filter(pr => typeof pr.since === 'number' && asked / 1000 - pr.since > UNWATCHED_S)
}

/**
 * The pane's line on `prs`, the pull requests long unwatched (0260), for a
 * row of `columns`, and its hover card: each reason once, in the CLI's
 * words, with whose it is where there are several. Null when there is none.
 */
export function unwatchedLine(prs: readonly Unwatched[], columns: number): { line: string; reasons: string[] } | null {
  if (prs.length === 0) return null
  const whys = [...new Set(prs.map(pr => pr.why))]
  return {
    line: NOT_WATCHED + prNames(prs, columns - NOT_WATCHED.length),
    reasons: whys.length === 1 ? whys : whys.map(why => `${prNames(prs.filter(pr => pr.why === why))}: ${why}`),
  }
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
 * What the band offers for `shuyi-crew` (0115, 0191): to install it where
 * the system finds none, to look again where it didn't answer, to update it
 * where it is older than this plugin, else nothing. Anything but null keeps
 * the mod looking.
 */
export function crewNeed(crew: CrewState, version: string | null, plugin: string | null): 'install' | 'look' | 'update' | null {
  if (crew === 'missing') return 'install'
  if (crew === 'silent') return 'look'
  if (version !== null && plugin !== null && isOlder(version, plugin)) return 'update'
  return null
}

/**
 * Why `$.process.run` rejected a look, from its error's text (0191). Claude
 * Code 2.1.353 says `failed to start: ENOENT: Command 'x' not found ...` for
 * a missing program, and `aborted: still running after <n>ms` for a timeout.
 * ENOENT alone isn't enough: a missing working folder gives it too. What it
 * can't place didn't answer, so it never offers an install.
 */
export function lookFailure(system: string): Reason {
  if (/ENOENT/.test(system) && /Command '[^']*' not found|spawn '?shuyi-crew'?(\s|$)/.test(system)) {
    return { crew: 'missing', plain: 'this app finds no such program', system }
  }
  const waited = /still running after (\d+)\s*ms/.exec(system)
  if (waited !== null) {
    return { crew: 'silent', plain: `no answer after ${Number(waited[1]) / 1000} seconds`, system }
  }
  return { crew: 'silent', plain: "this app couldn't run it", system }
}

/** Why a look that exited nonzero found nothing (0191). */
export function lookExit(exitCode: number, stderr: string): Reason {
  const line = lastLine(stderr)
  return {
    crew: 'silent',
    plain: `it stopped with exit code ${exitCode}`,
    system: `exit code ${exitCode}${line === '' ? '' : `: ${line}`}`,
  }
}

/** The failed looks in full, as `/studio crew` shows them (0191). */
export function failedLooksText(looks: { first: FailedLook; last: FailedLook } | null): string {
  if (looks === null) return 'Every look for Shuyi Crew in this session found it running.'
  const line = (which: string, look: FailedLook) =>
    `${which}: ${new Date(look.at).toISOString()}, ${look.crew === 'missing' ? 'not found' : "didn't answer"} (${look.plain}). The system said: ${look.system}`
  return [
    "Looks in this session that didn't find Shuyi Crew running:",
    line('First', looks.first),
    line('Last', looks.last),
  ].join('\n')
}

/** Each reason a refresh failed for, in the pane's words (0197). */
export const FAILURE_WORDS: Record<FailureKind, string> = {
  gone: "The project's folder is gone.",
  'not-started': "Shuyi Crew couldn't be started.",
  slow: "Shuyi Crew didn't answer in time.",
  error: 'Shuyi Crew answered with an error.',
  unreadable: "Shuyi Crew's answer couldn't be read.",
}

/** Why `$.process.run` rejected a refresh's read, from its error's text (0197): a timeout, or it never started. */
export function runFailure(system: string): Failure {
  return { kind: /still running after \d+\s*ms/.test(system) ? 'slow' : 'not-started', system }
}

/** When a reading was, as the person's clock says it (0197): "21:10", with the day before it on another day than `now`. */
export function readingTime(at: number, now: number): string {
  const then = new Date(at)
  const two = (n: number) => String(n).padStart(2, '0')
  const time = `${two(then.getHours())}:${two(then.getMinutes())}`
  if (then.toDateString() === new Date(now).toDateString()) return time
  // "Tue Dec 22 2026": the month and the day.
  const [, month, day] = then.toDateString().split(' ')
  return `${month} ${Number(day)}, ${time}`
}

/** The pane's line on an old reading (0197): how old what it draws is, where it draws something, and why. */
export function oldLine(old: OldReading, isDrawn: boolean): string {
  const why = FAILURE_WORDS[old.kind]
  return isDrawn ? `This is from ${old.from ?? 'earlier'}. ${why}` : why
}

/** The last failed refresh in full, as `/studio crew` shows it (0197). */
export function readFailureText(failure: (Failure & { at: number }) | null): string {
  if (failure === null) return 'Every read of the studio in this session went well.'
  return `The last read of the studio that failed: ${new Date(failure.at).toISOString()}. ${FAILURE_WORDS[failure.kind]} The system said: ${failure.system}`
}

/**
 * The clone's git folder in `git rev-parse --git-common-dir`'s answer, so
 * that two compare equal (0197); null for anything but one absolute path,
 * as a git too old for `--path-format` answers.
 */
export function cloneDir(stdout: string): string | null {
  const dir = stdout.trim().replace(/\\/g, '/').replace(/\/$/, '')
  if (dir.includes('\n') || !/^([A-Za-z]:)?\//.test(dir)) return null
  // Windows names a folder in any case.
  return /^[A-Za-z]:/.test(dir) ? dir.toLowerCase() : dir
}

/**
 * The clone's git folder and the checkout's own, in that order, from the
 * answer of `git rev-parse --git-common-dir --git-dir` (0232); null for
 * anything but two absolute paths.
 */
export function gitFolders(stdout: string): { common: string; own: string } | null {
  const [common, own, ...rest] = stdout.trim().split(/\r?\n/).map(line => line.trim().replace(/\\/g, '/').replace(/\/$/, ''))
  if (common === undefined || own === undefined || rest.length > 0) return null
  return [common, own].every(dir => /^([A-Za-z]:)?\//.test(dir)) ? { common, own } : null
}

/** How many ticks may pass without asking Crew (0232): a minute, as the cap moves with the machine and no file says so. */
export const ASK_TICKS = 12

/**
 * Whether a refresh asks Crew, which starts a process, or takes what the
 * pane has as still true (0232). `look` is what the files its answer hangs
 * on looked like just now, null where one couldn't be looked at; `good` is
 * the last read that went well, with its look and the ticks since.
 */
export function asksCrew(isAsked: boolean, hasFailed: boolean, look: string | null, good: { look: string | null; ticks: number } | null): boolean {
  if (isAsked || hasFailed || look === null || good === null) return true
  return look !== good.look || good.ticks >= ASK_TICKS
}

/** The main checkout of the clone whose git folder is `dir`, or null where it has none beside it (a bare one). */
export function mainCheckout(dir: string): string | null {
  return dir.endsWith('/.git') ? dir.slice(0, -'/.git'.length) : null
}

/** The one command the band's press runs (0115): `shuyi-crew` at this plugin's version, as its lockfile pins it. */
export function installArgv(version: string | null): string[] {
  return version === null
    ? ['cargo', 'install', 'shuyi-crew', '--locked']
    : ['cargo', 'install', 'shuyi-crew', '--version', version, '--locked']
}

/** The program cargo installs on Windows, the only system the names below are used on (0223). */
export const CREW_FILE = 'shuyi-crew.exe'

/** Studio's own folder in cargo's root, for an update's build (0223): made by it, and removed once the update is in. */
export const BUILD_DIR = 'shuyi-studio'

/** The file in cargo's root that says a chat is updating `shuyi-crew` (0223). */
export const LOCK_FILE = 'shuyi-studio.lock'

/** The name an update sets the installed program aside under, in its own folder (0223): `stamp` is when. */
export function asideName(stamp: number): string {
  return `${CREW_FILE}.studio-${stamp}`
}

/** The names among `names` that Studio set a program aside under (0223), the newest first; no other is matched. */
export function asideNames(names: string[]): string[] {
  const stampOf = (name: string) => Number(name.slice(asideName(0).length - 1))
  return names.filter(name => /^shuyi-crew\.exe\.studio-\d+$/.test(name)).sort((a, b) => stampOf(b) - stampOf(a))
}

/**
 * The folder cargo installs in, slashes forward (0223): `CARGO_INSTALL_ROOT`,
 * else `CARGO_HOME`, else `.cargo` in the person's folder; one that isn't
 * absolute is under `cwd`, as cargo reads it. Null where none is known.
 */
export function cargoRoot(installRoot: string | undefined, cargoHome: string | undefined, home: string | undefined, cwd: string): string | null {
  const named = installRoot || cargoHome || (home ? `${home}/.cargo` : '')
  if (named === '') return null
  const root = /^([A-Za-z]:)?[\\/]/.test(named) ? named : `${cwd}/${named}`
  return root.replace(/\\/g, '/').replace(/\/+$/, '')
}

/** Whether `cargo install --list` says its package `shuyi-crew` owns the program (0223): any other's is never set aside. */
export function ownsCrew(list: string): boolean {
  let isCrew = false
  for (const line of list.split(/\r\n|\r|\n/)) {
    if (/^\S/.test(line)) isCrew = line.startsWith('shuyi-crew v')
    else if (isCrew && line.trim() === CREW_FILE) return true
  }
  return false
}

/**
 * An update's build on Windows (0223): the whole of `installArgv`'s work,
 * its result in Studio's own folder under cargo's root `root`, so the
 * installed program isn't touched. `--force`, as one left there from
 * before would else count as built.
 */
export function buildArgv(version: string | null, root: string): string[] {
  const own = `${root}/${BUILD_DIR}`
  return [...installArgv(version), '--force', '--target-dir', `${own}/target`, '--root', `${own}/build`]
}

/** The install after `buildArgv` (0223): from what it built and fetched, so it takes a moment and no network. */
export function placeArgv(version: string | null, root: string): string[] {
  return [...installArgv(version), '--offline', '--target-dir', `${root}/${BUILD_DIR}/target`]
}

/** An error's words for the band (0223): a file call's reason alone, without its path. */
export function errorWords(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err)
  return text.match(/^.*\$\.fs\.\w+\(.*\) failed: (.+)$/s)?.[1] ?? text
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
