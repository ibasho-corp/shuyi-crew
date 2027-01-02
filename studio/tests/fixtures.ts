// Snapshots the tests draw, each as `shuyi-crew status --pane --json`
// would answer it (schema `shuyi-crew/status-pane/v1`). The words are
// the kind the conductor writes; none names an id, a branch or a path.

import type { Run, RunState, Snapshot } from '../types'

const DIGEST = `sha256:${'0'.repeat(64)}`

function run(item: string, state: RunState, group: string | null, title: string | null, reason: string | null = null): Run {
  return { item, title, group, state, reason, review: null, session: null }
}

/** The session id a fixture gives the run of `item` (0086): never a word the pane may draw. */
export function sessionOf(item: string): string {
  return `agent-${item}-5f3c9a`
}

/** `board` with a session for each run at a desk, as a conductor's helpers would have. */
export function withSessions(board: Snapshot): Snapshot {
  return {
    ...board,
    runs: board.runs.map(r => (r.state === 'queued' || r.state === 'landed' ? r : { ...r, session: sessionOf(r.item) })),
  }
}

/** The sketch's run: 13 pieces of 3D rendering in four groups. */
export const SKETCH: Snapshot = {
  schema: 'shuyi-crew/status-pane/v1',
  digest: DIGEST,
  cap: { cap: 10, agents: null, sessions: 10, bound: 'machine', sessions_bound: 'memory' },
  goal: '3D rendering',
  level: 'director',
  runs: [
    run('0101', 'landed', 'Lighting', 'Soft light falloff'),
    run('0102', 'landed', 'Lighting', 'Light probes'),
    run('0103', 'working', 'Lighting', 'Shared shader'),
    run('0104', 'waiting', 'Shadows', 'Cascaded shadows', 'after lighting finishes the shared shader'),
    run('0105', 'needs-you', 'Shadows', 'Jump shadow', 'how the jump shadow should land'),
    run('0106', 'working', 'Materials', 'Rough metal'),
    run('0107', 'working', 'Materials', 'Clear coat'),
    run('0108', 'landed', 'Materials', 'Base colour maps'),
    run('0109', 'snag', 'Tests', 'Lighting tests', 'a test fails on the new lighting'),
    run('0110', 'queued', 'Shadows', 'Contact shadows', 'after your answer'),
    run('0111', 'queued', 'Shadows', 'Shadow fade', 'after your answer'),
    run('0112', 'queued', 'Tests', 'Shadow tests', 'after your answer'),
    run('0113', 'queued', 'Lighting', 'Light fix'),
  ],
  threads: [{ runs: ['0104', '0103'], unread: 1 }],
  questions: 1,
  reviews: { waiting: 0, batch: 0 },
  groups: [
    { name: 'Lighting', ready: 1, running: 1, waiting: 0, landed: 2, line: null },
    { name: 'Shadows', ready: 0, running: 0, waiting: 3, landed: 0, line: 'after your answer' },
    { name: 'Materials', ready: 0, running: 2, waiting: 0, landed: 1, line: null },
    { name: 'Tests', ready: 0, running: 0, waiting: 1, landed: 0, line: 'after your answer' },
  ],
  plan_age: 3,
}

const STATES: RunState[] = ['working', 'needs-you', 'waiting', 'snag', 'working', 'needs-you', 'waiting', 'snag', 'working', 'working']

/**
 * The largest board: 10 workers at desks in every state, every emote,
 * landed and queued pieces, a thread between every room, the usage
 * window binding the cap.
 */
export const LARGEST: Snapshot = {
  ...SKETCH,
  cap: {
    cap: 3,
    agents: null,
    sessions: 10,
    bound: 'usage',
    sessions_bound: 'memory',
    why: 'Up to 3 at once while most of this five-hour window is used',
  },
  runs: [
    ...STATES.map((state, i) => run(`02${String(i).padStart(2, '0')}`, state, ['Lighting', 'Shadows', 'Materials', 'Tests', 'Audio'][i % 5]!, `Piece number ${i + 1}`, 'after the light pass')),
    ...Array.from({ length: 8 }, (_, i) => run(`03${String(i).padStart(2, '0')}`, 'landed', ['Lighting', 'Shadows', 'Materials', 'Tests', 'Audio'][i % 5]!, `Landed piece ${i + 1}`)),
    ...Array.from({ length: 6 }, (_, i) => run(`04${String(i).padStart(2, '0')}`, 'queued', null, null)),
  ],
  threads: [
    { runs: ['0200', '0201'], unread: 2 },
    { runs: ['0202', '0203'], unread: 0 },
    { runs: ['0204', '0200'], unread: 1 },
  ],
  questions: 2,
  groups: [
    { name: 'Lighting', ready: 2, running: 2, waiting: 0, landed: 2, line: 'the light pass first' },
    { name: 'Shadows', ready: 1, running: 0, waiting: 2, landed: 2, line: 'after your answer' },
    { name: 'Materials', ready: 0, running: 1, waiting: 1, landed: 2, line: null },
    { name: 'Tests', ready: 0, running: 0, waiting: 2, landed: 1, line: 'after the light pass' },
    { name: 'Audio', ready: 1, running: 1, waiting: 0, landed: 1, line: null },
    { name: null, ready: 6, running: 0, waiting: 0, landed: 0, line: null },
  ],
}

/** The sketch from the worktree of 0103's run, at work on the shared shader: `me` names it (0080). */
export const MINE: Snapshot = { ...SKETCH, me: '0103' }

/**
 * A course's board with no goal and no group named: its pieces all in the
 * one room, nothing landed yet.
 */
export const NO_GOAL: Snapshot = {
  ...SKETCH,
  goal: null,
  level: null,
  runs: [run('0501', 'working', null, 'First piece'), run('0502', 'queued', null, null)],
  threads: [],
  questions: 0,
  groups: [{ name: null, ready: 1, running: 1, waiting: 0, landed: 0, line: null }],
}

/**
 * No course in force (0110): the CLI's empty board, whatever runs the
 * journal holds open. The cap is there; no level is set.
 */
export const NO_COURSE: Snapshot = {
  ...SKETCH,
  goal: null,
  level: null,
  runs: [],
  threads: [],
  questions: 0,
  reviews: { waiting: 0, batch: 0 },
  groups: [],
  plan_age: null,
  me: null,
}

/** `board` as the CLI gives it since 0281: each group with its place by when it was first named, `null` for no group. */
export function withPlaces(board: Snapshot): Snapshot {
  let count = 0
  return { ...board, groups: board.groups.map(g => ({ ...g, named: g.name === null ? null : count++ })) }
}

/**
 * The sketch (0282) with a fifth group that hasn't started, and a piece in
 * no group: nothing marked, the order the groups were named in. Not
 * exported, as its map is `MARKED`'s, which the tests of every board hold.
 */
const IN_ORDER: Snapshot = withPlaces({
  ...SKETCH,
  runs: [
    ...SKETCH.runs,
    run('0114', 'queued', 'Footsteps', 'Footsteps on gravel, on wet stone and on the old wooden stairs'),
    run('0115', 'queued', 'Footsteps', 'Footsteps in snow'),
    run('0116', 'queued', null, 'Tidy the samples'),
  ],
  groups: [
    ...SKETCH.groups,
    { name: 'Footsteps', ready: 2, running: 0, waiting: 0, landed: 0, line: null },
    { name: null, ready: 1, running: 0, waiting: 0, landed: 0, line: null },
  ],
})

/**
 * The same course in a new order (0282), Footsteps, Tests, Shadows,
 * Lighting, Materials, then no group, with marks: a ticket of Footsteps
 * whose title is long, then the whole of Shadows.
 */
export const MARKED: Snapshot = {
  ...IN_ORDER,
  groups: [4, 3, 1, 0, 2, 5].map(i => IN_ORDER.groups[i]!),
  next: [{ item: '0114' }, { group: 'Shadows' }],
}

/** A board whose words would leak an id, a branch and a path: the guard must fail it. */
export const LEAKY: Snapshot = {
  ...SKETCH,
  goal: 'Finish 0046 on t0046-shuyi-studio',
  runs: [run('0601', 'waiting', 'Shadows', 'Edit src/registry.rs', 'reply E212')],
  threads: [],
  groups: [{ name: 'Shadows', ready: 0, running: 0, waiting: 1, landed: 0, line: 'blocked: no-footprint' }],
}

/** A crowded room (0086): twelve workers at desks in one group, beside a room of one. */
export const CROWDED: Snapshot = {
  ...SKETCH,
  runs: [
    ...STATES.concat(['needs-you', 'snag']).map((state, i) => run(`07${String(i).padStart(2, '0')}`, state, 'Shadows', `Shadow piece ${i + 1}`)),
    run('0790', 'working', 'Lighting', 'Shared shader'),
    run('0791', 'landed', 'Lighting', 'Light probes'),
  ],
  threads: [],
  groups: [
    { name: 'Shadows', ready: 0, running: 12, waiting: 0, landed: 0, line: null },
    { name: 'Lighting', ready: 0, running: 1, waiting: 0, landed: 1, line: null },
  ],
}

/**
 * The sketch between sessions (0089): every worker at a desk at work in a
 * session the conductor's helpers opened, but the needs-you piece (0105)
 * and the snag (0109), which have no session at work: two empty desks.
 */
export const BETWEEN: Snapshot = {
  ...withSessions(SKETCH),
  runs: withSessions(SKETCH).runs.map(r =>
    r.item === '0105' || r.item === '0109'
      ? { ...r, session: null, at_work: false }
      : { ...r, at_work: r.state !== 'queued' && r.state !== 'landed' },
  ),
}

/**
 * Nick's screenshot of 2026-12-21 (0186), as the CLI answers it since: one
 * room of six desks, two workers resumed by a message and recorded again,
 * a start never launched, and three pieces held. Two at work, two people.
 */
export const RESUMED: Snapshot = {
  ...SKETCH,
  runs: [
    { ...run('0143', 'waiting', 'Finish the release', 'The recorded run'), at_work: false },
    { ...run('0175', 'working', 'Finish the release', 'Landing results'), session: sessionOf('0175'), at_work: true },
    { ...run('0181', 'working', 'Finish the release', 'Safer pushes'), session: sessionOf('0181'), at_work: true },
    ...['0151', '0152', '0153'].map((item, i) => ({ ...run(item, 'waiting', 'Finish the release', `Held piece ${i + 1}`), at_work: false })),
  ],
  threads: [],
  questions: 0,
  groups: [{ name: 'Finish the release', ready: 0, running: 2, waiting: 4, landed: 0, line: null }],
}

/** The crowded room (0086) with every other piece at its desk between sessions (0089), but none that is working (0186): people and empty desks side by side. */
export const CROWDED_DESKS: Snapshot = {
  ...CROWDED,
  runs: CROWDED.runs.map((r, i) => (r.state === 'landed' ? r : { ...r, at_work: r.state === 'working' || i % 2 === 0 })),
}

/**
 * Nick's review of 0119: four groups with long names, as long as the
 * course "Finish 0.3.0" had, one of them 40 characters, each with a desk.
 */
export const LONG_NAMES: Snapshot = {
  ...SKETCH,
  runs: [
    run('0601', 'working', 'Conductor and its recorded run', 'Recorded run'),
    run('0602', 'needs-you', 'Studio in Codex and Grok Build', 'Codex pane', 'which pane to draw first'),
    run('0603', 'working', 'The studio pane fits its width and wraps', 'Pane width'),
    run('0604', 'landed', 'Teammates get released versions', 'Release channel'),
    run('0605', 'snag', 'Teammates get released versions', 'Release check'),
  ],
  threads: [],
  groups: [
    { name: 'Conductor and its recorded run', ready: 0, running: 1, waiting: 0, landed: 0, line: null },
    { name: 'Studio in Codex and Grok Build', ready: 0, running: 1, waiting: 0, landed: 0, line: null },
    { name: 'The studio pane fits its width and wraps', ready: 0, running: 1, waiting: 0, landed: 0, line: null },
    { name: 'Teammates get released versions', ready: 0, running: 1, waiting: 0, landed: 1, line: null },
  ],
}

/** The states a full room's desks take in turn (0153): every pose and every emote. */
const DESK_STATES: RunState[] = ['working', 'needs-you', 'waiting', 'snag']

/** `count` runs at desks in `group`, their items from `first`, every third one with no worker (an empty desk), but none that is working (0186) or only waits, which has no desk (0173). */
function desks(group: string, count: number, first: number): Run[] {
  return Array.from({ length: count }, (_, i) => {
    const state = DESK_STATES[i % DESK_STATES.length]!
    return { ...run(String(first + i).padStart(4, '0'), state, group, `${group} piece ${i + 1}`), at_work: state === 'working' || state === 'waiting' || i % 3 !== 2 }
  })
}

/** A board of rooms holding so many desks each (0153), named in order, with `landed` more pieces landed in each. */
function deskBoard(counts: number[], landed: number[] = []): Snapshot {
  const names = ['Smoother courses', 'Studio map', 'Landing', 'Watcher', 'Tickets', 'Hooks', 'Reports', 'Docs']
  const runs = counts.flatMap((count, i) => [
    ...desks(names[i]!, count, 1000 + 100 * i),
    ...Array.from({ length: landed[i] ?? 0 }, (_, j) => run(String(1050 + 100 * i + j), 'landed', names[i]!, `${names[i]} landed ${j + 1}`)),
  ])
  return {
    ...SKETCH,
    runs,
    threads: [],
    questions: 0,
    groups: counts.map((count, i) => ({ name: names[i]!, ready: 0, running: count, waiting: 0, landed: landed[i] ?? 0, line: null })),
  }
}

/** One room of 1, 7, 11 and 24 desks, alone (0153). */
export const ROOM_ALONE: Snapshot[] = [1, 7, 11, 24].map(count => deskBoard([count]))

/** The same rooms, each beside three rooms of one desk (0153). */
export const ROOM_BESIDE: Snapshot[] = [1, 7, 11, 24].map(count => deskBoard([count, 1, 1, 1]))

/**
 * Nick's screenshot of 2026-12-20 (0153): eight rooms of 11, 4, 2, 2, 2,
 * 1, 1 and 1 desks, the eleven drawn too small to click.
 */
export const SCREENSHOT: Snapshot = deskBoard([11, 4, 2, 2, 2, 1, 1, 1])

/** A room of 4 desks and 1 landed piece, and a room of 2 desks and 6 landed (0153). */
export const LANDED_ROOMS: Snapshot = deskBoard([4, 2], [1, 6])

/** A room of landed pieces only, beside a room of one desk (0153). */
export const LANDED_ONLY: Snapshot = deskBoard([0, 1], [3, 0])

/** `count` live workers of `group`, their items from `first`. */
function live(group: string, count: number, first: number): Run[] {
  return Array.from({ length: count }, (_, i) => ({ ...run(String(first + i), 'working', group, `${group} piece ${i + 1}`), at_work: true }))
}

/** `runs` as a board of the groups `names`, with no thread; a piece waiting is work to come. */
function boardOf(names: string[], runs: Run[]): Snapshot {
  const count = (name: string, is: (r: Run) => boolean) => runs.filter(r => r.group === name && is(r)).length
  return {
    ...SKETCH,
    runs,
    threads: [],
    questions: runs.filter(r => r.state === 'needs-you').length,
    groups: names.map(name => ({
      name,
      ready: 0,
      running: count(name, r => r.at_work === true),
      waiting: count(name, r => r.state === 'waiting' && r.at_work !== true),
      landed: count(name, r => r.state === 'landed'),
      line: null,
    })),
  }
}

/** Nick's screenshot of 2026-12-20 (0173's board A): three groups of 1, 2 and 1 live workers. */
export const LONE_ROOM: Snapshot = boardOf(
  ['Studio everywhere', 'The conductor', 'Release'],
  [...live('Studio everywhere', 1, 1100), ...live('The conductor', 2, 1200), ...live('Release', 1, 1300)],
)

/** Nick's screenshot of 2026-12-21 (0173's board B): 3 live workers, 1 with 2 landed crates, and 2. */
export const LONE_WIDE_ROOM: Snapshot = boardOf(
  ['Landing', 'Starting work', 'Release'],
  [
    ...live('Landing', 3, 1100),
    ...live('Starting work', 1, 1200),
    run('1250', 'landed', 'Starting work', 'Quick start'),
    run('1251', 'landed', 'Starting work', 'Clean start'),
    ...live('Release', 2, 1300),
  ],
)

/** A piece held with no worker (0173). */
const held = (item: string, group: string, title: string): Run => ({ ...run(item, 'waiting', group, title, 'after the release'), at_work: false })

/**
 * 0173's board C: a group of 1 live worker and 2 pieces held, one of 3
 * held, and one of a question and a failed check with no worker on
 * either, and 1 held. Six wait, and none of them has a desk.
 */
export const HELD: Snapshot = boardOf(
  ['Landing', 'Reports', 'Release'],
  [
    ...live('Landing', 1, 1100),
    held('1110', 'Landing', 'Quiet landing'),
    held('1111', 'Landing', 'Landing notes'),
    held('1200', 'Reports', 'Short reports'),
    held('1201', 'Reports', 'Report totals'),
    held('1202', 'Reports', 'Report colours'),
    { ...run('1300', 'needs-you', 'Release', 'Release name', 'what to call the release'), at_work: false },
    { ...run('1301', 'snag', 'Release', 'Release check', 'a test fails on the release'), at_work: false },
    held('1302', 'Release', 'Release notes'),
  ],
)

/** Board C once the first piece of its second group has a live worker (0173). */
export const HELD_STARTED: Snapshot = {
  ...HELD,
  runs: HELD.runs.map(r => (r.item === '1200' ? { ...r, state: 'working', reason: null, at_work: true } : r)),
  groups: HELD.groups.map(g => (g.name === 'Reports' ? { ...g, running: 1, waiting: 2 } : g)),
}

/** HELD_STARTED once each worker at work is paused (0130): still at its desk, waiting, and counted so. */
export const PAUSED: Snapshot = {
  ...HELD_STARTED,
  runs: HELD_STARTED.runs.map(r => (r.state === 'working' ? { ...r, state: 'waiting', reason: 'paused: a fix goes first' } : r)),
  groups: HELD_STARTED.groups.map(g => ({ ...g, running: 0, waiting: g.waiting + g.running })),
}

/** The states the first six pieces of `courseOf` take. */
const FIRST_STATES: RunState[] = ['landed', 'needs-you', 'working', 'waiting', 'queued', 'snag']

/** A course of `count` pieces (0179): one in each state first, then mostly waiting, one in ten landed. */
export function courseOf(count: number): Snapshot {
  return {
    ...SKETCH,
    goal: 'A long course',
    runs: Array.from({ length: count }, (_, i) =>
      run(String(2000 + i), FIRST_STATES[i] ?? (i % 10 === 0 ? 'landed' : 'waiting'), 'Lighting', `Course piece ${i + 1}`),
    ),
    threads: [],
    questions: 1,
    groups: [{ name: 'Lighting', ready: 1, running: 1, waiting: count, landed: 1, line: null }],
  }
}

/** The sketch with `count` pull requests not watched live since `since`, in seconds (0260), for the one reason `why`. */
export function unwatchedOf(count: number, since?: number, why = 'no watcher runs'): Snapshot {
  return { ...SKETCH, unwatched: Array.from({ length: count }, (_, i) => ({ number: 12 + i, title: `Course piece ${i + 1}`, why, ...(since === undefined ? {} : { since }) })) }
}
