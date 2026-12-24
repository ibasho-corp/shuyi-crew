import { expect, test } from 'claude-code/testing'

import { HOVER_MIN, HUB_R, MAP_MIN, MIN_DESK, PX_PER_COLUMN, RIGHT_MARGIN, SLIDER_HEIGHT, SVG_LIMIT, WIDTH, afterRefusal, cardSvg, chipSvg, chipWords, chips, hitButtons, hitMap, hoverWords, legendItems, mapAlt, mapSvg, mapWidthFor, nameLines, pillText, nameTextWidth, nameWidth, nextBarSvg, placeMap, knobProps, sliderLayout, sliderSvg, mapAspect } from '../hooks/map'
import type { Box, MapPlace } from '../hooks/map'
import { FAILURE_WORDS, LEVELS, asksAutoUpdate, capLine, cloneDir, countStates, crewNeed, crewVersion, failedLooksText, installArgv, isOlder, lastLine, levelInForce, levelIndex, levelLine, lookExit, lookFailure, mainCheckout, oldLine, parseSnapshot, readFailureText, readingTime, runFailure } from '../hooks/model'
import type { Snapshot } from '../types'
import { BETWEEN, CROWDED, CROWDED_DESKS, LANDED_ONLY, LANDED_ROOMS, LARGEST, LEAKY, LONG_NAMES, MINE, NO_COURSE, NO_GOAL, ROOM_ALONE, ROOM_BESIDE, SCREENSHOT, SKETCH, withSessions } from './fixtures'
import * as fixtures from './fixtures'
import { leak, leaks, svgWords } from './plain'

/** The map's usual width on the desktop, in CSS pixels: a pane body of 83 columns. */
const USUAL = mapWidthFor(83)

/** The widths 0153 holds a desk's size at, in CSS pixels: the narrowest the map is drawn, a middle one, the usual. */
const WIDTHS = [MAP_MIN, 420, USUAL]

/** 0153's boards: a room of 1, 7, 11 and 24 desks alone and beside three rooms of one, the screenshot's, the landed rooms. */
const FULL_ROOMS = [...ROOM_ALONE, ...ROOM_BESIDE, SCREENSHOT, LANDED_ROOMS, LANDED_ONLY]

test('the map at the largest board stays under one Svg\'s limit', async () => {
  const source = mapSvg(LARGEST, USUAL)
  expect(source.length).toBeLessThan(SVG_LIMIT)
  for (const emote of ['chibi-em-needs', 'chibi-em-wait', 'chibi-em-snag', 'shuyi-landed', 'chibi-em-talk']) {
    expect(source.includes(`href="#${emote}"`)).toBe(true)
    expect(legendItems(LARGEST).some(item => item.source.includes(`href="#${emote}"`))).toBe(true)
  }
  expect(legendItems(SKETCH).map(item => item.alt)).toEqual([
    '3 at work', '1 needs you', '1 waiting', '1 snag', '3 landed', '4 queued', 'talking',
  ])
})

test('after a refused edit only the `me` run at work waits, amber; a needs-you or a snag stays', async () => {
  const waits = (source: string) => source.match(/href="#chibi-w3-wait"/g)?.length ?? 0
  const drawn = afterRefusal(MINE)
  expect(drawn.runs.find(run => run.item === '0103')?.state).toBe('waiting')
  expect(drawn.runs.filter((run, i) => run.state !== MINE.runs[i]!.state).map(run => run.item)).toEqual(['0103'])
  expect(waits(mapSvg(drawn, USUAL))).toBe(waits(mapSvg(MINE, USUAL)) + 1)
  expect(mapSvg(drawn, USUAL)).toContain('style="color:#EF9F27;--chibi-screen:#854F0B"><title>Shared shader</title>')
  // No `me` (no run of this worktree, or a CLI before 0080): nothing changes.
  expect(afterRefusal(SKETCH)).toEqual(SKETCH)
  expect(afterRefusal({ ...SKETCH, me: null })).toEqual({ ...SKETCH, me: null })
  // A `me` run needing the user, or in a snag, keeps its state.
  for (const item of ['0105', '0109']) {
    expect(afterRefusal({ ...SKETCH, me: item }).runs).toEqual(SKETCH.runs)
  }
})

test('the map draws one ring segment per piece, a room per group, a thread per pair', async () => {
  const source = mapSvg(SKETCH, USUAL)
  expect(source.match(/stroke-width="6" stroke-dasharray/g)?.length).toBe(SKETCH.runs.length)
  for (const name of ['Lighting', 'Shadows', 'Materials', 'Tests']) {
    expect(source.includes(`>${name}</text>`)).toBe(true)
  }
  expect(source.match(/class="th"/g)?.length).toBe(1)
  expect(svgWords(source)).toContain('3/13')
  expect(mapSvg(NO_GOAL, USUAL).match(/class="th"/g)).toBe(null)
})

test('no word the drawings show leaks an id, a branch, a path or a hold code', async () => {
  for (const board of [SKETCH, LARGEST, NO_GOAL, NO_COURSE]) {
    const words = [
      ...svgWords(mapSvg(board, USUAL)),
      ...svgWords(nextBarSvg(board)),
      ...chips(board).map(({ group }) => chipWords(group)),
      ...LEVELS.flatMap((_, i) => [...svgWords(sliderSvg(300, i, false)), ...svgWords(sliderSvg(300, i, true))]),
      ...[null, ...LEVELS.map(stop => stop.word)].map(levelLine),
      mapAlt(board),
      ...legendItems(board).flatMap(item => svgWords(item.source)),
    ]
    expect(leaks(words)).toEqual([])
  }
})

test('the guard fails a board that would leak', async () => {
  const words = [...svgWords(mapSvg(LEAKY, USUAL)), ...chips(LEAKY).map(({ group }) => chipWords(group)), LEAKY.goal ?? '']
  expect(leaks(words).length).toBeGreaterThan(0)
  expect(leak('Finish 0046')).not.toBe(null)
  expect(leak('on t0046-shuyi-studio')).not.toBe(null)
  expect(leak('Edit src/registry.rs')).not.toBe(null)
  expect(leak('reply E212')).not.toBe(null)
  expect(leak('blocked: waits')).not.toBe(null)
  expect(leak('no-footprint')).not.toBe(null)
  expect(leak('after your answer')).toBe(null)
  expect(leak('A question needs you')).toBe(null)
})

test('the cap says the usage window when it binds, and the count otherwise', async () => {
  expect(capLine(SKETCH.cap)).toBe('Automatic, up to 10 at once')
  expect(capLine(LARGEST.cap)).toBe('Up to 3 at once while most of this five-hour window is used')
  // The user's own count, when it is what binds (0193).
  const asked = { ...SKETCH.cap!, cap: 3, agents: 3 }
  expect(capLine({ ...asked, bound: 'agents' })).toBe('Up to 3 at once, as you asked')
  expect(capLine({ ...asked, cap: 2, bound: 'machine' })).toBe('Automatic, up to 2 at once')
  expect(capLine(null)).toBe(null)
})

test('the level names its stop, and none until one is set', async () => {
  expect(levelIndex('director')).toBe(2)
  expect(levelIndex(null)).toBe(-1)
  expect(levelIndex('something else')).toBe(-1)
  // In force: the level set, else director, marked as the default (0099).
  expect(levelInForce('designer')).toEqual({ index: 1, isDefault: false })
  expect(levelInForce(null)).toEqual({ index: 2, isDefault: true })
  expect(levelLine('designer')).toBe('I ask about design and feel, never code.')
  expect(levelLine(null)).toMatch(/^Director is the default until you set a level: .* Press another stop to change it\.$/)
})

test('a snapshot is read, an unchanged answer kept, anything else refused', async () => {
  expect(parseSnapshot(JSON.stringify(SKETCH))).toEqual(SKETCH)
  expect(parseSnapshot(`{"unchanged":"sha256:${'0'.repeat(64)}"}`)).toBe('unchanged')
  expect(parseSnapshot('not json')).toBe(null)
  expect(parseSnapshot('{"schema":"other/v9","runs":[],"groups":[]}')).toBe(null)
})

test('the band names a plugin older than its shuyi-crew', async () => {
  expect(crewVersion('shuyi-crew 0.3.0\n')).toBe('0.3.0')
  expect(isOlder('0.2.0', '0.3.0')).toBe(true)
  expect(isOlder('0.3.0', '0.3.0')).toBe(false)
  expect(isOlder('0.10.0', '0.9.1')).toBe(false)
})

test('up next: a chip only for a group with work to come, and a bar that stretches', async () => {
  expect(chips(SKETCH).map(({ group }) => chipWords(group))).toEqual([
    'Lighting · 1 next',
    'Shadows · 3 next · after your answer',
    'Tests · 1 next · after your answer',
  ])
  const bar = nextBarSvg(SKETCH)
  expect(bar).toContain('width="100%" height="8"')
  expect(bar.includes('viewBox')).toBe(false)
  const chip = chipSvg(SKETCH.groups[1]!, 1)
  expect(chip.source).toContain('textLength=')
  expect(chip.width).toBeLessThan(240)
})

test('an emote sits over its worker, under its room\'s name; the talk bubble over its arc', async () => {
  const source = mapSvg(SKETCH, USUAL)
  // The Tests room: its name's row, then its one worker's snag cloud above the worker.
  const room = /<text x="([\d.]+)" y="([\d.]+)"[^>]*>Tests<\/text>/.exec(source)
  const cloud = /<use class="chibi-drift" href="#chibi-em-snag" x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)"/.exec(source)
  const snagger = /<use href="#chibi-w1-snag" x="([\d.]+)" y="([\d.]+)" width="([\d.]+)"/.exec(source)
  expect(room).not.toBe(null)
  expect(cloud).not.toBe(null)
  expect(snagger).not.toBe(null)
  const [nameY, cloudX, cloudY, cloudW, cloudH] = [Number(room![2]), Number(cloud![1]), Number(cloud![2]), Number(cloud![3]), Number(cloud![4])]
  const [workerX, workerY, workerW] = [Number(snagger![1]), Number(snagger![2]), Number(snagger![3])]
  expect(cloudY).toBeGreaterThan(nameY)
  expect(cloudY + cloudH).toBeLessThanOrEqual(workerY + 1)
  expect(cloudX).toBeGreaterThan(workerX)
  expect(cloudX + cloudW).toBeLessThan(workerX + workerW)
  // The talk bubble's foot is above the arc's highest point.
  const arc = /<path class="th" d="M[\d.]+ ([\d.]+) C[\d.]+ ([\d.]+) [\d.]+ [\d.]+ [\d.]+ ([\d.]+)"/.exec(source)
  const bubble = /href="#chibi-em-talk" x="[\d.]+" y="([\d.-]+)" width="18" height="16"/.exec(source)
  const [y1, top, y2] = [Number(arc![1]), Number(arc![2]), Number(arc![3])]
  expect(Number(bubble![1]) + 16).toBeLessThanOrEqual((y1 + y2 + 6 * top) / 8)
  expect(Number(bubble![1])).toBeGreaterThanOrEqual(0)
})

/** A number as the drawing rounds it. */
const round = (v: number) => Math.round(v * 100) / 100

/** A box as the drawing writes it. */
const drawn = (b: Box) => [round(b.x), round(b.y), round(b.w), round(b.h)]

/** The drawing without its `<defs>`, whose sprites use the desk themselves. */
const drawing = (source: string) => source.replace(/<defs>[\s\S]*?<\/defs>/g, '')

/** Each worker's body, in the order `mapSvg` draws them: its pose's `<use>` (a typist's first frame), or its empty desk's (0089). */
function bodiesIn(source: string): number[][] {
  const found = drawing(source).matchAll(/<use (?:class="chibi-fa" )?href="#chibi-(?:w\d-[a-z]+(?:-a)?|desk)" x="([\d.-]+)" y="([\d.-]+)" width="([\d.-]+)" height="([\d.-]+)"/g)
  return [...found].map(m => m.slice(1, 5).map(Number))
}

/** Each emote over a worker, in the order `mapSvg` draws them (the talk bubble is a thread's). */
function emotesIn(source: string): number[][] {
  const found = source.matchAll(
    /href="#chibi-em-(?:needs|snag)" x="([\d.-]+)" y="([\d.-]+)" width="([\d.-]+)" height="([\d.-]+)"|translate\(([\d.-]+) ([\d.-]+)\)"><use class="chibi-turn" href="#chibi-em-wait" width="([\d.-]+)" height="([\d.-]+)"/g,
  )
  return [...found].map(m => (m[1] !== undefined ? m.slice(1, 5) : m.slice(5, 9)).map(Number))
}

/** Whether `inner` lies in `outer`, give or take the drawing's rounding. */
const within = (inner: Box, outer: Box) =>
  inner.x >= outer.x - 0.01 && inner.y >= outer.y - 0.01 && inner.x + inner.w <= outer.x + outer.w + 0.01 && inner.y + inner.h <= outer.y + outer.h + 0.01

/** Whether two boxes share any area (touching edges is not overlapping). */
const overlaps = (a: Box, b: Box) => a.x < b.x + b.w - 1e-9 && b.x < a.x + a.w - 1e-9 && a.y < b.y + b.h - 1e-9 && b.y < a.y + a.h - 1e-9

test('one layout draws the workers and places their hit areas (0086\'s guard)', async () => {
  for (const board of [SKETCH, LARGEST, NO_GOAL, NO_COURSE, CROWDED, BETWEEN, CROWDED_DESKS, ...FULL_ROOMS]) {
    const place = placeMap(board, USUAL)
    const source = mapSvg(board, USUAL)
    const workers = place.rooms.flatMap(r => r.workers)
    // Every worker the map draws is one `placeMap` placed, where it placed it.
    expect(workers.length).toBe(board.runs.filter(r => r.state !== 'queued' && r.state !== 'landed').length)
    expect(bodiesIn(source)).toEqual(workers.map(w => drawn(w.body)))
    expect(emotesIn(source)).toEqual(workers.flatMap(w => (w.emote === null ? [] : [drawn(w.emote)])))
    // `hitMap` is the same workers' hit areas.
    expect(hitMap(board, USUAL)).toEqual(workers.map(w => ({ item: w.item, hit: w.hit })))
    const map: Box = { x: 0, y: 0, w: WIDTH, h: place.height }
    for (const room of place.rooms) {
      for (const w of room.workers) {
        expect(within(w.hit, map)).toBe(true)
        expect(within(w.hit, room.box)).toBe(true)
        expect(within(w.body, w.hit)).toBe(true)
        if (w.emote !== null) expect(within(w.emote, w.hit)).toBe(true)
        // From under the room's name.
        expect(w.hit.y).toBeGreaterThanOrEqual(room.label.bottom)
      }
    }
    for (const [i, a] of workers.entries()) {
      for (const b of workers.slice(i + 1)) expect(overlaps(a.hit, b.hit)).toBe(false)
    }
  }
})

test('a piece with no session at work draws as an empty desk with its state\'s mark and colour, never a person (0089)', async () => {
  const uses = (source: string, href: string) => drawing(source).match(new RegExp(`href="#${href}"`, 'g'))?.length ?? 0
  const at = mapSvg(withSessions(SKETCH), USUAL)
  const between = mapSvg(BETWEEN, USUAL)
  // With a session at work: the needs-you and the snag poses, no desk.
  expect(uses(at, 'chibi-w5-needs')).toBe(1)
  expect(uses(at, 'chibi-w1-snag')).toBe(1)
  expect(uses(at, 'chibi-desk')).toBe(0)
  // With none: two empty desks, no pose, each with its state's mark.
  expect(uses(between, 'chibi-w5-needs')).toBe(0)
  expect(uses(between, 'chibi-w1-snag')).toBe(0)
  expect(uses(between, 'chibi-desk')).toBe(2)
  expect(uses(between, 'chibi-em-needs')).toBe(1)
  expect(uses(between, 'chibi-em-snag')).toBe(1)
  // In its state's colour, its words on hover.
  expect(between).toContain('style="color:#D85A30;--chibi-screen:#D85A30"><title>Jump shadow: how the jump shadow should land</title><use href="#chibi-desk"')
  expect(between).toContain('style="color:#E24B4A;--chibi-screen:#E24B4A"><title>Lighting tests: a test fails on the new lighting</title><use href="#chibi-desk"')
  // The rest are people, as before.
  expect(uses(between, 'chibi-w3-wait')).toBe(1)
  const desks = placeMap(BETWEEN, USUAL).rooms.flatMap(r => r.workers).filter(w => w.desk).map(w => w.item)
  expect(desks.sort()).toEqual(['0105', '0109'])
  // A CLI before 0089 says nothing of it: every piece is a person.
  expect(placeMap(SKETCH, USUAL).rooms.flatMap(r => r.workers).every(w => !w.desk)).toBe(true)
  expect(leaks(svgWords(between))).toEqual([])
})

/** Every board `fixtures.ts` exports, alone or in a list, so a new one is held too. */
const EVERY_BOARD: [string, Snapshot][] = Object.entries(fixtures).flatMap(([name, value]) =>
  (Array.isArray(value) ? value : [value])
    .filter((v): v is Snapshot => typeof v === 'object' && v !== null && 'runs' in v)
    .map((board): [string, Snapshot] => [name, board]),
)

/** What a board says of its runs at work, each way the pane says it. */
function atWorkSaid(board: Snapshot) {
  const place = placeMap(board, USUAL)
  const workers = place.rooms.flatMap(r => r.workers)
  return {
    counted: countStates(board.runs).working,
    people: drawing(mapSvg(board, USUAL)).match(/class="chibi-fa"/g)?.length ?? 0,
    badges: place.rooms.flatMap(r => r.badge).filter(p => p.words.endsWith('at work')).reduce((sum, p) => sum + p.count, 0),
    legend: Number(legendItems(board).map(i => /^(\d+) at work$/.exec(i.alt)?.[1]).find(n => n !== undefined) ?? 0),
    emptyDesks: workers.filter(w => w.desk && w.run.state === 'working').length,
  }
}

test('the count at work is the people drawn at work, on every fixture board, and no working piece is an empty desk (0186\'s guard)', async () => {
  expect(EVERY_BOARD.length).toBeGreaterThan(15)
  for (const [name, board] of EVERY_BOARD) {
    const { counted, people, badges, legend, emptyDesks } = atWorkSaid(board)
    expect({ name, people, badges, legend, emptyDesks }).toEqual({ name, people: counted, badges: counted, legend: counted, emptyDesks: 0 })
  }
  expect(atWorkSaid(fixtures.RESUMED).people).toBe(2)
  // The board as the CLI answered it before: a working run with no worker.
  const before = { ...fixtures.RESUMED, runs: fixtures.RESUMED.runs.map(r => (r.item === '0175' ? { ...r, session: null, at_work: false } : r)) }
  expect(atWorkSaid(before)).toMatchObject({ counted: 2, people: 1, emptyDesks: 1 })
})

test('the guard fails a worker moved without its hit area', async () => {
  const workers = placeMap(CROWDED, USUAL).rooms.flatMap(r => r.workers)
  const moved = { ...workers[3]!.body, x: workers[3]!.body.x + workers[3]!.hit.w }
  expect(within(moved, workers[3]!.hit)).toBe(false)
  expect(bodiesIn(mapSvg(CROWDED, USUAL))[3]).not.toEqual(drawn(moved))
})

test('each button over the map is its hit area scaled, painted so none covers another\'s (0086)', async () => {
  for (const board of [SKETCH, LARGEST, CROWDED].map(withSessions)) {
    for (const columns of [40, 83, 120]) {
      const mapWidth = mapWidthFor(columns)
      const place = placeMap(board, mapWidth)
      const mapHeight = Math.round((mapWidth * place.height) / WIDTH)
      const buttons = hitButtons(board, mapWidth, mapHeight)
      const hits = new Map(hitMap(board, mapWidth).map(h => [h.item, h.hit]))
      expect(buttons.map(b => b.item).sort()).toEqual([...hits.keys()].sort())
      buttons.forEach((b, i) => {
        const hit = hits.get(b.item)!
        // Whole percentages, the only kind a Box takes, rounded down.
        expect(b.span.width).toMatch(/^\d{1,3}%$/)
        expect(b.span.height).toMatch(/^\d{1,3}%$/)
        expect(parseInt(b.span.width, 10)).toBe(Math.floor((100 * (hit.x + hit.w)) / place.width))
        expect(parseInt(b.span.height, 10)).toBe(Math.floor((100 * (hit.y + hit.h)) / place.height))
        // The card, from the span's far corner back, lies in the hit area
        // scaled to the map, and covers all but the last percent of it.
        const [kx, ky] = [mapWidth / place.width, mapHeight / place.height]
        const [farX, farY] = [(parseInt(b.span.width, 10) * mapWidth) / 100, (parseInt(b.span.height, 10) * mapHeight) / 100]
        expect(farX - b.card.width).toBeGreaterThanOrEqual(hit.x * kx - 1e-6)
        expect(farY - b.card.height).toBeGreaterThanOrEqual(hit.y * ky - 1e-6)
        expect(farX).toBeLessThanOrEqual((hit.x + hit.w) * kx + 1e-6)
        expect(farY).toBeLessThanOrEqual((hit.y + hit.h) * ky + 1e-6)
        expect(b.card.width).toBeGreaterThan(hit.w * kx - mapWidth / 100 - 1)
        expect(b.card.height).toBeGreaterThan(hit.h * ky - mapHeight / 100 - 1)
        // A Box spans from the map's top-left to its worker's far corner and
        // takes the pointer there: none covers a button painted before it
        // (neighbours' slots touch, which is no cover).
        for (const earlier of buttons.slice(0, i)) {
          const h = hits.get(earlier.item)!
          const covers = h.x < hit.x + hit.w - 1e-9 && h.y < hit.y + hit.h - 1e-9
          expect(covers).toBe(false)
        }
        // The hover card: one clear column past the card, the worker's words.
        const cardLeft = farX - b.card.width
        const gap =
          b.hover.side === 'right'
            ? cardLeft + b.hover.offset * PX_PER_COLUMN - (hit.x + hit.w) * kx
            : hit.x * kx - (farX - b.hover.offset * PX_PER_COLUMN)
        expect(gap).toBeGreaterThanOrEqual(PX_PER_COLUMN - 1e-6)
        expect(b.hover.words).toBe(hoverWords(b.run))
        // As wide as its words, or as the room the map leaves on its side.
        const start = b.hover.side === 'right' ? cardLeft + b.hover.offset * PX_PER_COLUMN : farX - b.hover.offset * PX_PER_COLUMN
        const room = Math.floor((b.hover.side === 'right' ? mapWidth - start : start) / PX_PER_COLUMN)
        expect(b.hover.width).toBe(Math.max(HOVER_MIN, Math.min(b.hover.words.length + 4, room)))
        if (room >= HOVER_MIN) expect(b.hover.width).toBeLessThanOrEqual(room)
      })
    }
  }
  const card = cardSvg(40, 90)
  expect(card).toContain('fill-opacity="0.01"')
  expect(svgWords(card)).toEqual([])
})

test('a hover card says the worker\'s map words and its state', async () => {
  const run = SKETCH.runs.find(r => r.item === '0104')!
  expect(hoverWords(run)).toBe('Cascaded shadows: after lighting finishes the shared shader · waiting')
  expect(hoverWords({ ...run, title: null, reason: null, state: 'working' })).toBe('Shadows · at work')
  expect(leaks([...SKETCH.runs, ...LARGEST.runs].map(hoverWords))).toEqual([])
})

test('the slider\'s layout places each stop and the knob: on the level set, else on Director, marked as the default (0099)', async () => {
  for (const width of [240, 622, 900]) {
    const place = sliderLayout(width, 1, false)
    expect(place.stops.map(s => s.label)).toEqual(LEVELS.map(l => l.label))
    // Evenly spread, each in the middle of its quarter: the nearest stop to a point is the one whose quarter holds it.
    place.stops.forEach((stop, i) => expect(Math.abs(stop.x - (width * (2 * i + 1)) / 8)).toBeLessThan(1e-9))
    expect(place.knob.x).toBe(place.stops[1]!.x)
    const unset = levelInForce(null)
    const byDefault = sliderLayout(width, unset.index, unset.isDefault)
    expect(byDefault.knob.x).toBe(byDefault.stops[2]!.x)
    expect(byDefault.knob.isDefault).toBe(true)
    // VS Code's drawing: the knob's dot where the layout puts it, every label, "default" only for the default.
    const set = sliderSvg(width, 1, false)
    expect(set).toContain(`width="${width}" height="${SLIDER_HEIGHT}"`)
    expect(set).toContain(`<circle cx="${Math.round(place.knob.x * 100) / 100}" cy="12" r="6"`)
    for (const stop of LEVELS) expect(svgWords(set)).toContain(stop.label)
    expect(svgWords(set)).not.toContain('default')
    const def = sliderSvg(width, unset.index, true)
    expect(svgWords(def)).toContain('default')
    expect(svgWords(def)).toContain('Director, the default')
    // No dashed ring on the default (0119: Nick's review): "default" under it says so.
    expect(def).not.toContain('stroke-dasharray')
    expect(sliderSvg(width, unset.index, true, false)).not.toContain('stroke-dasharray')
    // The desktop's drawing leaves the knob and the fill to its region: a ring on every stop, no dot, the default's mark kept.
    const bare = sliderSvg(width, unset.index, true, false)
    expect(bare.match(/ r="4"/g)).toHaveLength(LEVELS.length)
    expect(bare.includes(' r="6"')).toBe(false)
    expect(bare.includes('stroke-width="3"')).toBe(false)
    expect(svgWords(bare)).toContain('default')
  }
})

test('the knob\'s region reads the stops the drawing draws, and the guard fails if they ever differ (0099)', async () => {
  const ringsOf = (source: string) => [...source.matchAll(/<circle cx="([\d.]+)" cy="12" r="4"/g)].map(f => Number(f[1]))
  for (const width of [240, 622, 900]) {
    for (const [chosen, isDefault] of [[2, true], [0, false], [3, false]] as const) {
      const props = knobProps(width, chosen, isDefault)
      const rings = ringsOf(sliderSvg(width, chosen, isDefault, false))
      expect(rings).toHaveLength(props.stops.length)
      props.stops.forEach((x, i) => expect(Math.abs(x - rings[i]!)).toBeLessThan(0.01))
      expect(props.colors).toEqual(LEVELS.map(l => l.color))
      expect(props.index).toBe(chosen)
      expect(props.isDefault).toBe(isDefault)
      expect(props.height).toBe(SLIDER_HEIGHT)
      // The fill stops short of each ring: its gap is past a ring's radius and stroke.
      expect(props.gap).toBeGreaterThan(4 + 0.75)
      // Plain data, as a region's props must be.
      expect(JSON.parse(JSON.stringify(props))).toEqual(props)
    }
  }
  // The guard: a stop moved in the region's props and not in the drawing fails it.
  const moved = { ...knobProps(622, 2, true), stops: knobProps(622, 2, true).stops.map((x, i) => (i === 1 ? x + 3 : x)) }
  const rings = ringsOf(sliderSvg(622, 2, true, false))
  expect(moved.stops.every((x, i) => Math.abs(x - rings[i]!) < 0.01)).toBe(false)
})

test('the band offers an install where shuyi-crew is missing, a look where it didn\'t answer, an update where it is older than the plugin, else nothing (0115, 0191)', async () => {
  expect(crewNeed('missing', null, '0.2.0')).toBe('install')
  expect(crewNeed('silent', null, '0.2.0')).toBe('look')
  expect(crewNeed('runs', '0.1.9', '0.2.0')).toBe('update')
  expect(crewNeed('runs', '0.2.0', '0.2.0')).toBe(null)
  expect(crewNeed('runs', '0.3.0', '0.2.0')).toBe(null)
  expect(crewNeed('runs', null, '0.2.0')).toBe(null)
  expect(installArgv('0.2.0')).toEqual(['cargo', 'install', 'shuyi-crew', '--version', '0.2.0', '--locked'])
  expect(installArgv(null)).toEqual(['cargo', 'install', 'shuyi-crew', '--locked'])
  expect(lastLine('   Compiling a\r\n  Compiling b  \n\n')).toBe('Compiling b')
  expect(lastLine('\n')).toBe('')
})

test('the auto-update ask is for a copy a marketplace installed, once, and never where the settings turn it on (0115)', async () => {
  const cached = 'C:\\Users\\n\\.claude\\plugins\\cache\\shuyi-crew\\shuyi-studio\\0.2.0'
  expect(asksAutoUpdate(cached, undefined, false)).toBe(true)
  expect(asksAutoUpdate('/home/n/.claude/plugins/cache/shuyi-crew/shuyi-studio/0.2.0', {}, false)).toBe(true)
  expect(asksAutoUpdate(cached, { 'shuyi-crew': { source: {}, autoUpdate: true } }, false)).toBe(false)
  expect(asksAutoUpdate(cached, { 'shuyi-crew': { autoUpdate: false } }, false)).toBe(true)
  expect(asksAutoUpdate(cached, undefined, true)).toBe(false)
  expect(asksAutoUpdate('/home/n/.claude/dev-mods/x/shuyi-studio', undefined, false)).toBe(false)
  expect(asksAutoUpdate('D:/crew/studio', undefined, false)).toBe(false)
})

test('every room, its border included, lies inside the map at each pane width (0119\'s guard)', async () => {
  for (const board of [SKETCH, LARGEST, NO_GOAL, NO_COURSE, CROWDED, BETWEEN, CROWDED_DESKS, LONG_NAMES, ...FULL_ROOMS]) {
    for (const columns of [30, 60, 83, 120]) {
      const mapWidth = mapWidthFor(columns)
      const place = placeMap(board, mapWidth)
      // The map leaves the pane's scrollbar its room, never wider than the body.
      expect(mapWidth).toBeLessThanOrEqual(columns * PX_PER_COLUMN - RIGHT_MARGIN)
      const k = mapWidth / place.width
      for (const { box } of place.rooms) {
        // A border 1 unit wide, drawn centred on the box's edge.
        expect((box.x - 0.5) * k).toBeGreaterThanOrEqual(0)
        expect((box.x + box.w + 0.5) * k).toBeLessThanOrEqual(mapWidth + 1e-9)
        expect(box.y + box.h).toBeLessThanOrEqual(place.height)
      }
    }
  }
  // A pane that says nothing of its width still gets a map.
  expect(mapWidthFor(undefined)).toBe(MAP_MIN)
  expect(mapWidthFor(0)).toBe(MAP_MIN)
})

test('a room\'s long name wraps inside its room and is drawn whole, its room grown to hold it (0119)', async () => {
  const place = placeMap(LONG_NAMES, USUAL)
  const source = mapSvg(LONG_NAMES, USUAL)
  const long = place.rooms.find(r => r.room.name.length === 40)
  expect(long).not.toBe(undefined)
  for (const { room, box, label, workers } of place.rooms) {
    // Every word of the name, in order, on its lines.
    expect(label.lines.join(' ')).toBe(room.name)
    label.lines.forEach((line, i) => {
      // Each line inside the room: from after the icon to short of its right edge.
      expect(box.x + 23 + nameTextWidth(line)).toBeLessThanOrEqual(box.x + box.w)
      expect(source).toContain(`y="${Math.round((box.y + 16 + 13 * i) * 100) / 100}" font-size="11" font-weight="500"`)
      expect(svgWords(source)).toContain(line)
    })
    // The lines above the room's desks, and the room as tall as its row's longest name needs.
    expect(label.bottom).toBeLessThanOrEqual(box.y + box.h - 34)
    for (const w of workers) expect(w.hit.y).toBeGreaterThanOrEqual(label.bottom)
  }
  expect(long!.label.lines.length).toBeGreaterThan(1)
  // Rooms in one row share a height, so their floors line up.
  const tops = new Map<number, number>()
  for (const { box } of place.rooms) {
    if (tops.has(box.y)) expect(tops.get(box.y)).toBe(box.h)
    tops.set(box.y, box.h)
  }
  // A word wider than a line is broken, never clipped.
  const word = nameLines('Supercalifragilisticexpialidocious', 40)
  expect(word.join('')).toBe('Supercalifragilisticexpialidocious')
  for (const line of word) expect(nameTextWidth(line)).toBeLessThanOrEqual(40)
  expect(nameLines('Lighting', nameWidth(100))).toEqual(['Lighting'])
})

test('the progress ring stands a few px clear of the rooms above and below it, at each pane width (0119)', async () => {
  for (const board of [SKETCH, LARGEST, NO_GOAL, NO_COURSE, LONG_NAMES]) {
    const place = placeMap(board, USUAL)
    const source = mapSvg(board, USUAL)
    // The hub drawn where the layout puts it, its disc the ring's outer edge.
    expect(source).toContain(`cy="${place.hubY}" r="${HUB_R}"`)
    for (const columns of [30, 60, 83, 120]) {
      const at = placeMap(board, mapWidthFor(columns))
      const k = mapWidthFor(columns) / at.width
      for (const { box } of at.rooms) {
        // Half the 1-unit border outside each box.
        const gap = box.y < at.hubY ? at.hubY - HUB_R - (box.y + box.h + 0.5) : box.y - 0.5 - (at.hubY + HUB_R)
        expect(gap * k).toBeGreaterThanOrEqual(2.5)
      }
    }
  }
})

/** The map's height in CSS pixels as the pane draws it `mapWidth` wide. */
const heightFor = (place: MapPlace, mapWidth: number) => Math.round((mapWidth * place.height) / place.width)

/** The desks whose hit area, or whose button's card, is under `MIN_DESK` CSS pixels either way: 0153's guard. */
function underMinimum(place: MapPlace, mapWidth: number, cards: { item: string; card: { width: number; height: number } }[]): string[] {
  const k = mapWidth / place.width
  const small = place.rooms.flatMap(r => r.workers).filter(w => w.hit.w * k < MIN_DESK || w.hit.h * k < MIN_DESK).map(w => w.item)
  return [...small, ...cards.filter(b => b.card.width < MIN_DESK || b.card.height < MIN_DESK).map(b => b.item)]
}

/** The rows of desks in a placed room: the distinct tops of its hit areas. */
const deskRows = (workers: { hit: Box }[]) => new Set(workers.map(w => Math.round(w.hit.y * 100))).size

test('a desk keeps a size you can click: at least 32 by 32 CSS pixels, inside its room, over no other, at each width (0153)', async () => {
  expect(MIN_DESK).toBe(32)
  expect(WIDTHS).toEqual([240, 420, 606])
  for (const board of [...ROOM_ALONE, ...ROOM_BESIDE, SCREENSHOT]) {
    for (const mapWidth of WIDTHS) {
      const place = placeMap(board, mapWidth)
      const mapHeight = heightFor(place, mapWidth)
      const buttons = hitButtons(board, mapWidth, mapHeight)
      const workers = place.rooms.flatMap(r => r.workers)
      expect(workers.length).toBe(board.runs.filter(r => r.state !== 'queued' && r.state !== 'landed').length)
      expect(buttons.length).toBe(workers.length)
      expect(underMinimum(place, mapWidth, buttons)).toEqual([])
      const map: Box = { x: 0, y: 0, w: WIDTH, h: place.height }
      for (const room of place.rooms) {
        expect(within(room.box, map)).toBe(true)
        for (const w of room.workers) {
          expect(within(w.hit, room.box)).toBe(true)
          expect(within(w.hit, map)).toBe(true)
        }
      }
      for (const [i, a] of workers.entries()) {
        for (const b of workers.slice(i + 1)) expect(overlaps(a.hit, b.hit)).toBe(false)
      }
      // Painted so no button's Box covers one painted before it.
      const hits = new Map(workers.map(w => [w.item, w.hit]))
      buttons.forEach((b, i) => {
        const hit = hits.get(b.item)!
        for (const earlier of buttons.slice(0, i)) {
          const h = hits.get(earlier.item)!
          expect(h.x < hit.x + hit.w - 1e-9 && h.y < hit.y + hit.h - 1e-9).toBe(false)
        }
      })
    }
  }
})

test('a full room wraps its desks onto more rows and grows taller, and the map holds every room (0153)', async () => {
  for (const board of [...ROOM_ALONE, ...ROOM_BESIDE, SCREENSHOT]) {
    for (const mapWidth of WIDTHS) {
      const place = placeMap(board, mapWidth)
      // A room of one desk, at this width.
      const one = placeMap(ROOM_ALONE[0]!, mapWidth).rooms[0]!.box.h
      for (const room of place.rooms) {
        if (deskRows(room.workers) > 1) expect(room.box.h).toBeGreaterThan(one)
        expect(room.box.y + room.box.h).toBeLessThanOrEqual(place.height)
        // Its name whole, above its desks.
        expect(room.label.lines.join(' ')).toBe(room.room.name)
        for (const line of room.label.lines) expect(room.box.x + 23 + nameTextWidth(line)).toBeLessThanOrEqual(room.box.x + room.box.w)
        for (const w of room.workers) expect(w.hit.y).toBeGreaterThanOrEqual(room.label.bottom - 1e-9)
      }
      expect(mapAspect(board, mapWidth)).toBe(place.height / WIDTH)
    }
  }
  // Eleven and 24 desks don't fit one row of a narrow map; 24 not of the usual one either.
  const rowsOf = (board: Snapshot, mapWidth: number) => deskRows(placeMap(board, mapWidth).rooms[0]!.workers)
  expect(rowsOf(ROOM_ALONE[0]!, MAP_MIN)).toBe(1)
  expect(rowsOf(ROOM_ALONE[2]!, MAP_MIN)).toBeGreaterThan(1)
  expect(rowsOf(ROOM_ALONE[3]!, MAP_MIN)).toBeGreaterThan(1)
  expect(rowsOf(ROOM_ALONE[3]!, USUAL)).toBeGreaterThan(1)
  expect(rowsOf(ROOM_ALONE[2]!, USUAL)).toBe(1)
  // The screenshot's eleven take a row of rooms of their own.
  for (const mapWidth of WIDTHS) {
    const place = placeMap(SCREENSHOT, mapWidth)
    expect(place.rooms.filter(r => r.box.y === place.rooms[0]!.box.y).length).toBe(1)
    expect(place.rooms.length).toBe(8)
  }
})

test('a desk\'s hit area is its whole slot: it holds its body and its emote, and neighbours share an edge (0153)', async () => {
  for (const board of FULL_ROOMS) {
    for (const mapWidth of WIDTHS) {
      for (const room of placeMap(board, mapWidth).rooms) {
        for (const w of room.workers) {
          expect(within(w.body, w.hit)).toBe(true)
          if (w.emote !== null) expect(within(w.emote, w.hit)).toBe(true)
        }
        const rows = new Map<number, typeof room.workers>()
        for (const w of room.workers) {
          const key = Math.round(w.hit.y * 100)
          rows.set(key, [...(rows.get(key) ?? []), w])
        }
        const tops = [...rows.keys()].sort((a, b) => a - b)
        tops.forEach((top, i) => {
          const row = rows.get(top)!.sort((a, b) => a.hit.x - b.hit.x)
          // Side by side, no strip between two desks.
          row.slice(1).forEach((w, j) => expect(Math.abs(w.hit.x - (row[j]!.hit.x + row[j]!.hit.w))).toBeLessThan(1e-6))
          // One row under the other, from under the name to the room's foot.
          const below = tops[i + 1]
          if (below !== undefined) expect(Math.abs(row[0]!.hit.y + row[0]!.hit.h - rows.get(below)![0]!.hit.y)).toBeLessThan(1e-6)
        })
        if (tops.length > 0) expect(Math.abs(rows.get(tops[0]!)![0]!.hit.y - room.label.bottom)).toBeLessThan(1e-6)
      }
    }
  }
})

test('a landed mark gives way: never bigger than the smallest worker in its room, never over a desk, and the rest counted (0153)', async () => {
  for (const board of [LANDED_ROOMS, LANDED_ONLY, SKETCH, LARGEST, CROWDED, SCREENSHOT]) {
    for (const mapWidth of WIDTHS) {
      const place = placeMap(board, mapWidth)
      const source = mapSvg(board, mapWidth)
      const k = mapWidth / place.width
      for (const room of place.rooms) {
        const landed = room.room.runs.filter(r => r.state === 'landed').length
        expect(room.crates.length + room.more).toBe(landed)
        expect(room.more).toBeGreaterThanOrEqual(0)
        if (room.more > 0) expect(svgWords(source)).toContain(`+${room.more} landed`)
        // The smallest worker body in the room; with none, a worker at the least size.
        const least = (MIN_DESK * place.width) / mapWidth
        const smallest = room.workers.length > 0
          ? { w: Math.min(...room.workers.map(w => w.body.w)), h: Math.min(...room.workers.map(w => w.body.h)) }
          : { w: least, h: (least * 56) / 68 }
        for (const [i, crate] of room.crates.entries()) {
          expect(crate.box.w).toBeLessThanOrEqual(smallest.w + 1e-9)
          expect(crate.box.h).toBeLessThanOrEqual(smallest.h + 1e-9)
          expect(within(crate.box, room.box)).toBe(true)
          for (const w of room.workers) expect(overlaps(crate.box, w.hit)).toBe(false)
          for (const other of room.crates.slice(i + 1)) expect(overlaps(crate.box, other.box)).toBe(false)
        }
        for (const w of room.workers) {
          expect(w.hit.w * k).toBeGreaterThanOrEqual(MIN_DESK)
          expect(w.hit.h * k).toBeGreaterThanOrEqual(MIN_DESK)
        }
      }
      expect(underMinimum(place, mapWidth, hitButtons(board, mapWidth, heightFor(place, mapWidth)))).toEqual([])
    }
  }
  // The two rooms of the ticket: 4 desks and 1 landed, 2 desks and 6 landed.
  for (const mapWidth of WIDTHS) {
    const [four, two] = placeMap(LANDED_ROOMS, mapWidth).rooms
    expect(four!.workers.length).toBe(4)
    expect(four!.crates.length + four!.more).toBe(1)
    expect(two!.workers.length).toBe(2)
    expect(two!.crates.length + two!.more).toBe(6)
  }
  // At the usual width a crate is drawn, well under a worker's height.
  const usual = placeMap(LANDED_ROOMS, USUAL).rooms[0]!
  expect(usual.crates.length).toBe(1)
  expect(usual.crates[0]!.box.h).toBeLessThan(usual.workers[0]!.body.h)
})

test('the guard fails a desk placed under the minimum, as the old one-row layout placed eleven (0153\'s guard)', async () => {
  const place = placeMap(SCREENSHOT, MAP_MIN)
  expect(underMinimum(place, MAP_MIN, [])).toEqual([])
  // The layout before 0153: one row, the room's width shared among its desks.
  const room = place.rooms[0]!
  const ww = (room.box.w - 8) / room.workers.length
  const old: MapPlace = {
    ...place,
    rooms: [{ ...room, workers: room.workers.map((w, i) => ({ ...w, hit: { ...w.hit, x: room.box.x + 4 + i * ww, w: ww } })) }, ...place.rooms.slice(1)],
  }
  expect(underMinimum(old, MAP_MIN, []).sort()).toEqual(room.workers.map(w => w.item).sort())
  // And a button's card under it.
  expect(underMinimum(place, MAP_MIN, [{ item: 'a desk', card: { width: 31, height: 40 } }])).toEqual(['a desk'])
  // Under the narrowest width the map is drawn at, the layout keeps that width's sizes: nothing breaks.
  expect(placeMap(SCREENSHOT, 60).rooms.flatMap(r => r.workers).length).toBe(24)
})

test('the map of a full room stays under one Svg\'s limit, and leaks nothing (0153)', async () => {
  for (const board of FULL_ROOMS) {
    for (const mapWidth of WIDTHS) {
      const source = mapSvg(board, mapWidth)
      expect(source.length).toBeLessThan(SVG_LIMIT)
      expect(source.includes('NaN')).toBe(false)
      expect(leaks(svgWords(source))).toEqual([])
    }
  }
  for (const mapWidth of WIDTHS) expect(mapSvg(LARGEST, mapWidth).length).toBeLessThan(SVG_LIMIT)
})

/** A board of one room named long enough to wrap, `working` at work and `needs` needing you, beside a room of one (0161). */
function badgeBoard(working: number, needs: number): Snapshot {
  const base = ROOM_BESIDE[0]!
  const room = 'Studio map badges and counts'
  const mk = (i: number, state: 'working' | 'needs-you') => ({ ...base.runs[0]!, item: String(2000 + i), title: `Badge piece ${i}`, group: room, state, at_work: true })
  const runs = [
    ...Array.from({ length: working }, (_, i) => mk(i, 'working')),
    ...Array.from({ length: needs }, (_, i) => mk(500 + i, 'needs-you')),
    { ...base.runs[0]!, item: '2999', title: 'Badge waiting', group: room, state: 'waiting' as const },
    ...base.runs.filter(r => r.group !== base.runs[0]!.group),
  ]
  return { ...base, runs, groups: [{ name: room, ready: 0, running: runs.length, waiting: 0, landed: 0, line: null }, ...base.groups.slice(1)] }
}

const inside = (a: Box, b: Box) => a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h

test('a room\'s title bar badges its workers at work and those that need you, beside its name, at 240 and 606 px (0161)', async () => {
  for (const width of [MAP_MIN, 606]) {
    for (const [working, needs] of [[7, 2], [7, 0], [0, 2], [0, 0]] as const) {
      const board = badgeBoard(working, needs)
      const placed = placeMap(board, width).rooms.find(r => r.room.name.startsWith('Studio map'))!
      const expected = [...(working > 0 ? [[String(working), '#378ADD']] : []), ...(needs > 0 ? [[String(needs), '#D85A30']] : [])]
      expect(placed.badge.map(p => [p.text, p.color])).toEqual(expected)
      const source = mapSvg(board, width)
      if (working > 0) expect(source).toContain(`<title>${working} at work</title>`)
      if (needs > 0) expect(source).toContain(`<title>${needs} need you</title>`)
      const box = placed.box
      const nameRight = placed.badge.length === 0 ? box.x + 23 + nameWidth(box.w) : placed.badge[0]!.box.x - 3
      for (const pill of placed.badge) {
        expect(inside(pill.box, box)).toBe(true)
        expect(pill.box.y + pill.box.h).toBeLessThanOrEqual(placed.label.bottom)
      }
      for (const line of placed.label.lines) expect(box.x + 23 + nameTextWidth(line)).toBeLessThanOrEqual(nameRight + 1e-9)
      // The hover and the alt text keep every state's count.
      expect(source).toContain('1 waiting')
      expect(mapAlt(board)).toContain('waiting')
    }
  }
})

test('a badge\'s number is capped at 99+ and two pills never pass three characters each (0161)', async () => {
  expect([0, 9, 99, 100, 5000].map(pillText)).toEqual(['0', '9', '99', '99+', '99+'])
  const placed = placeMap(badgeBoard(150, 120), 606).rooms.find(r => r.room.name.startsWith('Studio map'))!
  expect(placed.badge.map(p => p.text)).toEqual(['99+', '99+'])
  expect(placed.badge.every(p => p.text.length <= 3)).toBe(true)
  expect(inside(placed.badge[0]!.box, placed.box)).toBe(true)
})

// 0156: the legend leaves out a count of none; no empty room; no spokes.
const THREE_STATES: Snapshot = {
  ...SKETCH,
  runs: SKETCH.runs.filter(run => ['working', 'waiting', 'queued'].includes(run.state)),
  threads: [],
}

test('the legend draws only the states some piece is in, and talking only with a thread drawn', async () => {
  const states = new Set(THREE_STATES.runs.map(run => run.state))
  expect(legendItems(THREE_STATES).length).toBe(states.size)
  expect(legendItems(THREE_STATES).some(item => / 0 |^0 |talking/.test(item.alt))).toBe(false)
  expect(legendItems(SKETCH).at(-1)?.alt).toBe('talking')
  // A thread whose runs are not on the board is not drawn, so no "talking".
  const stale = { ...THREE_STATES, threads: [{ runs: ['9998', '9999'], unread: 0 }] }
  expect(legendItems(stale).some(item => item.alt === 'talking')).toBe(false)
  expect(mapSvg(SKETCH, USUAL).match(/class="th"/g)?.length).toBe(1)
  expect(legendItems(NO_COURSE)).toEqual([])
})

test('a group with no piece on the map draws no room, and the rooms keep their colours', async () => {
  const empty = { ...SKETCH, groups: [...SKETCH.groups, { ...SKETCH.groups[0]!, name: 'Smoother courses', line: null }] }
  expect(mapSvg(empty, USUAL)).not.toContain('>Smoother courses</text>')
  expect(placeMap(empty, USUAL).rooms.map(r => r.room.index)).toEqual(placeMap(SKETCH, USUAL).rooms.map(r => r.room.index))
  expect(placeMap(NO_COURSE, USUAL).rooms.length).toBe(1)
})

test('the map draws no spoke between the hub and a room, and still the talking thread', async () => {
  for (const board of [SKETCH, LARGEST, ...FULL_ROOMS]) {
    for (const width of WIDTHS) {
      expect(mapSvg(board, width)).not.toContain('<line')
    }
  }
  expect(mapSvg(SKETCH, USUAL)).toContain('stroke-dasharray="4 4"')
})

test('a long room name beside its badge wraps to at most two lines at 606 px, and never runs under the badge at 240 (0161)', async () => {
  const long = 'Watching and claims and landing'
  for (const base of [ROOM_BESIDE[0]!, ROOM_BESIDE[1]!]) {
    const g = base.runs[0]!.group
    const board = { ...base, runs: base.runs.map(r => (r.group === g ? { ...r, group: long } : r)), groups: base.groups.map((x, i) => (i === 0 ? { ...x, name: long } : x)) }
    for (const width of [MAP_MIN, 606]) {
      const placed = placeMap(board, width).rooms.find(r => r.room.name === long)!
      if (width === 606) expect(placed.label.lines.length).toBeLessThanOrEqual(2)
      expect(placed.label.lines.length).toBeLessThan(long.split(' ').length)
      const right = placed.badge.length === 0 ? placed.box.x + placed.box.w - 6 : placed.badge[0]!.box.x - 3
      for (const line of placed.label.lines) expect(placed.box.x + 23 + nameTextWidth(line)).toBeLessThanOrEqual(right + 1e-9)
    }
  }
})

test('a long room name beside a room of eight desks moves to a row with room, at most two lines, at 606 and 300 px (0161)', async () => {
  const spec: [string, Snapshot['runs'][number]['state'][]][] = [
    ['Renderer', ['working', 'working', 'working', 'working', 'working', 'working', 'needs-you', 'needs-you']],
    ['Watching and claims and landing', ['working', 'needs-you', 'waiting']],
    ['Shadows', ['working', 'landed', 'waiting']],
    ['Tests', ['needs-you']],
    ['Polish', ['waiting', 'landed']],
  ]
  let id = 3000
  const runs = spec.flatMap(([group, states]) => states.map((state, k) => ({ ...SKETCH.runs[0]!, item: String(id++), title: `Piece ${k + 1}`, group, state })))
  const groups = spec.map(([name]) => ({ name, ready: 0, running: 1, waiting: 0, landed: 0, line: null }))
  const board: Snapshot = { ...SKETCH, runs, threads: [], groups }
  for (const width of [606, 300]) {
    const placed = placeMap(board, width).rooms.find(r => r.room.name.startsWith('Watching'))!
    expect(placed.label.lines.length).toBeLessThanOrEqual(2)
    const right = placed.badge[0]!.box.x - 3
    for (const line of placed.label.lines) expect(placed.box.x + 23 + nameTextWidth(line)).toBeLessThanOrEqual(right + 1e-9)
  }
})

test('a look that failed is missing only where the system found no such program (0191)', async () => {
  // The words of Claude Code 2.1.353's `$.process.run`, and its stub's in the pane's tests.
  const gone = "shuyi-studio: $.process.run(shuyi-crew) failed to start: ENOENT: Command 'shuyi-crew' not found or is in an unsafe location (current directory)"
  expect(lookFailure(gone)).toEqual({ crew: 'missing', plain: 'this app finds no such program', system: gone })
  expect(lookFailure("failed to start: ENOENT: Command 'shuyi-crew' not found").crew).toBe('missing')
  const late = 'shuyi-studio: $.process.run(shuyi-crew) aborted: still running after 5000ms'
  expect(lookFailure(late)).toEqual({ crew: 'silent', plain: 'no answer after 5 seconds', system: late })
  // A missing working folder is ENOENT too, and no missing program.
  const folder = "failed to start: ENOENT: no such file or directory, uv_spawn 'C:\\bin\\shuyi-crew.exe'"
  expect(lookFailure(folder).crew).toBe('silent')
  expect(lookFailure('failed to start: EACCES: permission denied').crew).toBe('silent')
  expect(lookExit(3, 'a\nno store\n')).toEqual({ crew: 'silent', plain: 'it stopped with exit code 3', system: 'exit code 3: no store' })
  expect(lookExit(1, '').system).toBe('exit code 1')
  const text = failedLooksText({ first: { ...lookFailure(gone), at: 0 }, last: { ...lookFailure(late), at: 60000 } })
  expect(text).toContain(`First: 1970-01-01T00:00:00.000Z, not found (this app finds no such program). The system said: ${gone}`)
  expect(text).toContain(`Last: 1970-01-01T00:01:00.000Z, didn't answer (no answer after 5 seconds). The system said: ${late}`)
  expect(failedLooksText(null)).toMatch(/found it running/)
})

test('an old reading\'s line: its age, and each reason in plain words (0197)', () => {
  const kinds = Object.keys(FAILURE_WORDS) as (keyof typeof FAILURE_WORDS)[]
  expect(kinds.length).toBe(5)
  const lines = kinds.flatMap(kind => [oldLine({ kind, from: '21:10' }, true), oldLine({ kind, from: null }, true), oldLine({ kind, from: null }, false)])
  expect(new Set(lines).size).toBe(15)
  expect(leaks(lines)).toEqual([])
  expect(lines).toContain("This is from 21:10. Shuyi Crew didn't answer in time.")
  expect(lines).toContain("This is from earlier. The project's folder is gone.")
  expect(lines).toContain("Shuyi Crew couldn't be started.")
})

test('a reading\'s time is the person\'s clock, with the day once it is another (0197)', () => {
  const at = new Date(2026, 11, 2, 21, 5).getTime()
  expect(readingTime(at, new Date(2026, 11, 2, 23, 59).getTime())).toBe('21:05')
  expect(readingTime(at, new Date(2026, 11, 3, 0, 1).getTime())).toBe('Dec 2, 21:05')
})

test('a rejected read timed out or never started; its words are kept in full (0197)', () => {
  expect(runFailure('aborted: still running after 10000ms').kind).toBe('slow')
  expect(runFailure('failed to start: ENOENT: no such folder').kind).toBe('not-started')
  expect(readFailureText(null)).toMatch(/went well/)
  expect(readFailureText({ kind: 'error', system: 'exit code 3: locked', at: 0 })).toBe(
    'The last read of the studio that failed: 1970-01-01T00:00:00.000Z. Shuyi Crew answered with an error. The system said: exit code 3: locked',
  )
})

test('a clone\'s git folder compares equal however Windows spells it, and an old git\'s echo is none (0197)', () => {
  expect(cloneDir('D:\\Game\\.git\n')).toBe('d:/game/.git')
  expect(cloneDir('/home/Me/game/.git\n')).toBe('/home/Me/game/.git')
  expect(cloneDir('--path-format=absolute\n.git\n')).toBe(null)
  expect(cloneDir('.git\n')).toBe(null)
  expect(mainCheckout('d:/game/.git')).toBe('d:/game')
  expect(mainCheckout('/srv/game.git')).toBe(null)
})
