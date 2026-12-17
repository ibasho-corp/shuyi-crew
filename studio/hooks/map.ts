// The studio map and the pane's other drawings, as SVG text: pure
// functions of the snapshot, laid out as pane-v4.html shows. Today's goal
// glows at the hub, ringed by one segment per piece in its state's colour;
// a room per group sits on a spoke, thicker where more work went; pixel
// workers sit at desks in each room, each state in its pose; a dashed
// thread joins two runs that talk; a legend names every emote.

import { COLOR, LEGEND, LEVELS, TALK, countStates, groupName, runName } from './model'
import type { Group, Run, RunState, Snapshot, Thread } from './model'
import { SPRITE_CSS, SYMBOLS } from './sprites'

/** The map's width, in its own units. */
export const WIDTH = 336

/** How many times its own size the map asks to be drawn at, the slot's width capping it. */
export const DRAWN = 4

/** The most characters one `Svg` takes. */
export const SVG_LIMIT = 131072

/** A room's colours, a fixed set taken in the rooms' order. */
const ROOMS = [
  { wall: '#412402', floor: '#633806', edge: '#BA7517', text: '#FAEEDA', chip: '#FAEEDA', ink: '#412402', icon: 'chibi-ic-lighting' },
  { wall: '#26215C', floor: '#3C3489', edge: '#7F77DD', text: '#EEEDFE', chip: '#EEEDFE', ink: '#26215C', icon: 'chibi-ic-shadows' },
  { wall: '#04342C', floor: '#085041', edge: '#1D9E75', text: '#E1F5EE', chip: '#E1F5EE', ink: '#04342C', icon: 'chibi-ic-materials' },
  { wall: '#173404', floor: '#27500A', edge: '#639922', text: '#EAF3DE', chip: '#EAF3DE', ink: '#173404', icon: 'chibi-ic-tests' },
]

/** The room style of the `index`th room. */
export function roomStyle(index: number) {
  return ROOMS[index % ROOMS.length]!
}

/** Each working pose, by a worker's place in its room. */
const TYPISTS = ['chibi-w1-type', 'chibi-w6-type', 'chibi-w2-type']

/** The map's own animations, beside the sprites'. */
const MAP_CSS =
  '@keyframes th{to{stroke-dashoffset:-12}}.th{animation:th 1s linear infinite}' +
  '@keyframes gl{50%{opacity:.08}}.gl{animation:gl 2.6s ease-in-out infinite}' +
  'text{font-family:system-ui,sans-serif}'

/** Text made safe inside SVG markup. */
export function esc(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

/** One number for SVG, without float noise. */
function n(value: number): string {
  return String(Math.round(value * 100) / 100)
}

/** A room: its group and the runs in it. */
type Room = { name: string; line: string | null; runs: Run[]; index: number }

/** The rooms, in the conductor's order; a run in no named group goes to "Other". */
export function rooms(snapshot: Snapshot): Room[] {
  const list: Room[] = snapshot.groups.map((group: Group, index) => ({
    name: groupName(group.name),
    line: group.line,
    runs: [],
    index,
  }))
  for (const run of snapshot.runs) {
    let room = list.find(r => r.name === groupName(run.group))
    if (room === undefined) {
      room = { name: groupName(run.group), line: null, runs: [], index: list.length }
      list.push(room)
    }
    room.runs.push(run)
  }
  return list
}

/** Whether a run has a worker at a desk (queued pieces wait in the ring only). */
function atDesk(run: Run): boolean {
  return run.state !== 'landed' && run.state !== 'queued'
}

/** A room's counts in words, for its hover. */
function roomWords(room: Room): string {
  const counts = countStates(room.runs)
  const said = LEGEND.filter(([state]) => counts[state] > 0).map(([state, words]) => `${counts[state]} ${words}`)
  const line = room.line === null ? '' : ` (${room.line})`
  return `${room.name}: ${said.length === 0 ? 'nothing yet' : said.join(', ')}${line}`
}

/** A worker's hover: what the run is, and its line. */
function workerWords(run: Run): string {
  return run.reason === null ? runName(run) : `${runName(run)}: ${run.reason}`
}

/** Where a room was drawn: its box. */
type Box = { x: number; y: number; w: number; h: number }

/** One worker at its desk, in its state's pose and colour. */
function worker(run: Run, slot: number, x: number, y: number, w: number): string {
  const s = w / 68
  const h = 56 * s
  const title = `<title>${esc(workerWords(run))}</title>`
  const at = (dx: number, dy: number): [number, number] => [x + dx * s, y + dy * s]
  switch (run.state) {
    case 'working': {
      const pose = TYPISTS[slot % TYPISTS.length]
      const delay = slot === 0 ? '' : ` style="animation-delay:${n(0.2 * slot)}s"`
      return (
        `<g style="color:${COLOR.working}">${title}` +
        `<use class="chibi-fa" href="#${pose}-a" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"${delay}/>` +
        `<use class="chibi-fb" href="#${pose}-b" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"${delay}/></g>`
      )
    }
    case 'needs-you': {
      const [ex, ey] = at(25, -25)
      return (
        `<g style="color:${COLOR['needs-you']};--chibi-screen:${COLOR['needs-you']}">${title}` +
        `<use href="#chibi-w5-needs" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        `<use class="chibi-bob" href="#chibi-em-needs" x="${n(ex)}" y="${n(ey)}" width="${n(18 * s)}" height="${n(20 * s)}"/>`
      )
    }
    case 'waiting': {
      const [ex, ey] = at(28, -22)
      return (
        `<g style="color:${COLOR.waiting};--chibi-screen:#854F0B">${title}` +
        `<use href="#chibi-w3-wait" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        `<g transform="translate(${n(ex)} ${n(ey)})"><use class="chibi-turn" href="#chibi-em-wait" width="${n(14 * s)}" height="${n(18 * s)}"/></g>`
      )
    }
    case 'snag': {
      const [ex, ey] = at(22, -26)
      return (
        `<g style="color:${COLOR.snag};--chibi-screen:${COLOR.snag}">${title}` +
        `<use href="#chibi-w1-snag" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        `<use class="chibi-drift" href="#chibi-em-snag" x="${n(ex)}" y="${n(ey)}" width="${n(26 * s)}" height="${n(22 * s)}"/>`
      )
    }
    default:
      return ''
  }
}

/** A room, its workers and its landed crates. */
function room(r: Room, box: Box): string {
  const style = roomStyle(r.index)
  const { x, y, w, h } = box
  const floorY = y + h - 34
  let out =
    `<g><title>${esc(roomWords(r))}</title>` +
    `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${h}" rx="8" fill="${style.wall}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="34" rx="8" fill="${style.floor}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="10" fill="${style.floor}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="2" fill="${style.edge}" opacity=".5"/>` +
    `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${h}" rx="8" fill="none" stroke="${style.edge}"/>` +
    `<use href="#${style.icon}" x="${n(x + 7)}" y="${n(y + 6)}" width="12" height="12"/>` +
    `<text x="${n(x + 23)}" y="${n(y + 16)}" font-size="11" font-weight="500" fill="${style.text}">${esc(r.name)}</text></g>`
  const desk = r.runs.filter(atDesk)
  const landed = r.runs.filter(run => run.state === 'landed')
  const crates = Math.min(landed.length, 4)
  const crateW = crates === 0 ? 0 : Math.min(20, (w - 8) / (crates + 1))
  const room = w - 8 - crates * (crateW + 1)
  const ww = desk.length === 0 ? 0 : Math.min(68, room / desk.length)
  desk.forEach((run, slot) => {
    out += worker(run, slot, x + 4 + slot * ww, y + 38 + (68 - ww) * (56 / 68), ww)
  })
  landed.slice(0, crates).forEach((run, i) => {
    const cx = x + w - 4 - (crates - i) * (crateW + 1)
    out += `<use href="#chibi-em-landed" x="${n(cx)}" y="${n(y + h - 30)}" width="${n(crateW)}" height="${n(crateW * 1.2)}"><title>${esc(runName(run))}</title></use>`
  })
  if (landed.length > crates) {
    out += `<text x="${n(x + w - 6)}" y="${n(y + 30)}" font-size="9" fill="${style.text}" text-anchor="end">+${landed.length - crates} landed</text>`
  }
  return out
}

/** The hub: one ring segment per piece in its state's colour, and the count. */
function hub(snapshot: Snapshot, cx: number, cy: number): string {
  const runs = snapshot.runs
  const r = 29
  const c = 2 * Math.PI * r
  let out =
    `<circle cx="${cx}" cy="${cy}" r="37" fill="#2C2C2A"/>` +
    `<circle class="gl" cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="#7F77DD" stroke-width="16" opacity=".25"/>`
  if (runs.length > 0) {
    const seg = c / runs.length
    const gap = runs.length === 1 ? 0 : Math.min(2.2, seg / 3)
    runs.forEach((run, i) => {
      out +=
        `<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="${COLOR[run.state]}" stroke-width="6" ` +
        `stroke-dasharray="${n(seg - gap)} ${n(c - seg + gap)}" stroke-dashoffset="${n(-(i * seg + gap / 2))}" ` +
        `transform="rotate(-90 ${cx} ${cy})"><title>${esc(workerWords(run))}</title></circle>`
    })
  }
  const landed = countStates(runs).landed
  out +=
    `<text x="${cx}" y="${cy + 3}" font-size="16" font-weight="500" fill="#F1EFE8" text-anchor="middle">${landed}/${runs.length}</text>` +
    `<text x="${cx}" y="${cy + 16}" font-size="11" fill="#B4B2A9" text-anchor="middle">landed</text>`
  return out
}

/** A thread between two rooms, dashed purple, with what it is on hover. */
function thread(t: Thread, runs: Run[], boxes: Map<string, Box>): string {
  const [a, b] = t.runs.map(item => runs.find(run => run.item === item))
  if (a === undefined || b === undefined) return ''
  const [ba, bb] = [boxes.get(groupName(a.group)), boxes.get(groupName(b.group))]
  if (ba === undefined || bb === undefined) return ''
  const [x1, y1, x2, y2] = [ba.x + ba.w * 0.25, ba.y + 2, bb.x + bb.w * 0.75, bb.y + 2]
  const top = Math.min(y1, y2) - 20
  const unread = t.unread > 0 ? ` (${t.unread} unread)` : ''
  return (
    `<path class="th" d="M${n(x1)} ${n(y1)} C${n(x1)} ${n(top)} ${n(x2)} ${n(top)} ${n(x2)} ${n(y2)}" fill="none" ` +
    `stroke="${TALK}" stroke-width="1.5" stroke-dasharray="4 4"><title>${esc(`${runName(a)} is talking with ${runName(b)}${unread}`)}</title></path>` +
    `<circle cx="${n(x1)}" cy="${n(y1)}" r="2" fill="${TALK}"/><circle cx="${n(x2)}" cy="${n(y2)}" r="2" fill="${TALK}"/>` +
    `<use class="chibi-bob" href="#chibi-em-talk" x="${n((x1 + x2) / 2 - 9)}" y="${n(top + 4)}" width="18" height="16"/>`
  )
}

/** The emote or swatch the legend shows for a state. */
function legendMark(state: RunState, x: number, y: number): string {
  const emote: Partial<Record<RunState, [string, number, number]>> = {
    'needs-you': ['chibi-em-needs', 14, 16],
    waiting: ['chibi-em-wait', 11, 14],
    snag: ['chibi-em-snag', 19, 16],
    landed: ['chibi-em-landed', 13, 16],
  }
  const mark = emote[state]
  if (mark === undefined) {
    return `<rect x="${x}" y="${y + 4}" width="8" height="8" rx="2" fill="${COLOR[state]}"/>`
  }
  return `<use href="#${mark[0]}" x="${x}" y="${y}" width="${mark[1]}" height="${mark[2]}"/>`
}

/** The legend: every emote, with how many pieces show it. */
function legend(snapshot: Snapshot, y: number): string {
  const counts = countStates(snapshot.runs)
  const entries: string[] = LEGEND.map(([state, words], i) => {
    const x = (i % 4) * 84
    const row = y + Math.floor(i / 4) * 22
    return (
      legendMark(state, x, row) +
      `<text x="${x + 22}" y="${row + 12}" font-size="11" fill="#B4B2A9"><tspan fill="${COLOR[state]}" font-weight="500">${counts[state]}</tspan> ${esc(words)}</text>`
    )
  })
  const tx = 2 * 84
  const ty = y + 22
  entries.push(
    `<use href="#chibi-em-talk" x="${tx}" y="${ty}" width="14" height="12"/>` +
      `<path d="M${tx + 16} ${ty + 7}h12" stroke="${TALK}" stroke-width="1.5" stroke-dasharray="3 2"/>` +
      `<text x="${tx + 32}" y="${ty + 12}" font-size="11" fill="#B4B2A9">talking</text>` +
      `<text x="${3 * 84}" y="${ty + 12}" font-size="11" fill="#888780">colour = state</text>`,
  )
  return entries.join('')
}

/** The map's height for a snapshot. */
function layout(snapshot: Snapshot) {
  const list = rooms(snapshot)
  const top = list.slice(0, Math.ceil(list.length / 2))
  const bottom = list.slice(top.length)
  return { list, top, bottom }
}

/** The boxes of one row of rooms, each as wide as the work it holds. */
function row(list: Room[], y: number): [Room, Box][] {
  const gap = 8
  // A room is never so narrow that a worker's emote covers its name.
  const weights = list.map(r => Math.max(1.4, r.runs.filter(atDesk).length + 0.35 * r.runs.filter(run => run.state === 'landed').length))
  const sum = weights.reduce((a, b) => a + b, 0)
  const room = WIDTH - gap * Math.max(0, list.length - 1)
  let x = 0
  return list.map((r, i) => {
    const w = (room * weights[i]!) / sum
    const box: Box = { x, y, w, h: 100 }
    x += w + gap
    return [r, box]
  })
}

/** What the map says, for a reader that can't see it. */
export function mapAlt(snapshot: Snapshot): string {
  const head = `Studio map: ${countStates(snapshot.runs).landed} of ${snapshot.runs.length} pieces landed`
  return [head, ...rooms(snapshot).map(roomWords)].join('; ')
}

/** The studio map, as one SVG document. */
export function mapSvg(snapshot: Snapshot): string {
  const { top, bottom } = layout(snapshot)
  const cx = WIDTH / 2
  const topY = 20
  const hubY = topY + 100 + 38
  const bottomY = hubY + 38
  const roomsEnd = bottom.length > 0 ? bottomY + 100 : hubY + 40
  const legendY = roomsEnd + 10
  const height = legendY + 44
  const placed = [...row(top, topY), ...row(bottom, bottomY)]
  const boxes = new Map(placed.map(([r, box]) => [r.name, box]))
  const spokes = placed
    .map(([r, box]) => {
      const end = box.y < hubY ? box.y + box.h - 2 : box.y + 2
      const weight = Math.min(6, 2 + r.runs.filter(run => run.state !== 'queued').length)
      return `<line x1="${cx}" y1="${hubY}" x2="${n(box.x + box.w / 2)}" y2="${n(end)}" stroke-width="${weight}"/>`
    })
    .join('')
  return (
    // Drawn wide, so the pane draws it at the whole width it has: an
    // `Svg` takes its markup's own width up to its slot (Nick's review,
    // 2026-12-17: the map was too small at its own 336).
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${n(height)}" width="${WIDTH * DRAWN}" height="${n(height * DRAWN)}">` +
    `<style>${SPRITE_CSS}${MAP_CSS}</style><defs>${SYMBOLS}</defs>` +
    `<g stroke="#5F5E5A" stroke-linecap="round">${spokes}</g>` +
    placed.map(([r, box]) => room(r, box)).join('') +
    snapshot.threads.map(t => thread(t, snapshot.runs, boxes)).join('') +
    hub(snapshot, cx, hubY) +
    legend(snapshot, legendY) +
    '</svg>'
  )
}

/** A chip's words: the group, how many of its pieces come next, and the conductor's line. */
export function chipWords(group: Group): string {
  const line = group.line === null ? '' : ` · ${group.line}`
  return `${groupName(group.name)} · ${group.ready + group.waiting} next${line}`
}

/** About how wide a chip's words draw at the chips' size. */
function chipWidth(words: string): number {
  return 20 + words.length * 5.3
}

/**
 * "Up next": a bar of the next work by group, and a small chip per group
 * with work to come, flowing in rows as pane-v4 draws them.
 */
export function upNextSvg(snapshot: Snapshot): string {
  const groups = snapshot.groups
  const next = groups.map(g => g.ready + g.waiting)
  const total = next.reduce((a, b) => a + b, 0)
  let bar = `<rect x="0" y="0" width="${WIDTH}" height="6" rx="3" fill="#D3D1C7" opacity=".4"/>`
  if (total > 0) {
    let x = 0
    const visible = next.filter(v => v > 0).length
    const room = WIDTH - 2 * (visible - 1)
    groups.forEach((g, i) => {
      const count = next[i] ?? 0
      if (count === 0) return
      const w = (room * count) / total
      bar += `<rect x="${n(x)}" y="0" width="${n(w)}" height="6" rx="3" fill="${roomStyle(i).edge}"><title>${esc(groupName(g.name))}</title></rect>`
      x += w + 2
    })
  }
  let [x, y] = [0, 12]
  const chips = groups
    .map((g, i) => {
      if ((next[i] ?? 0) === 0) return ''
      const style = roomStyle(i)
      const words = chipWords(g)
      const w = Math.min(WIDTH, chipWidth(words))
      if (x > 0 && x + w > WIDTH) [x, y] = [0, y + 18]
      const chip =
        `<rect x="${n(x)}" y="${y}" width="${n(w)}" height="14" rx="5" fill="${style.chip}"/>` +
        `<use href="#${style.icon}" x="${n(x + 4)}" y="${y + 2}" width="10" height="10"/>` +
        `<text x="${n(x + 17)}" y="${y + 10.5}" font-size="9.5" fill="${style.ink}">${esc(words)}</text>`
      x += w + 4
      return chip
    })
    .join('')
  const height = total > 0 ? y + 16 : 8
  const icons = SYMBOLS.match(/<symbol id="chibi-ic-[^]*?<\/symbol>/g)?.join('') ?? ''
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${height}" width="${WIDTH}" height="${height}">` +
    `<style>text{font-family:system-ui,sans-serif}</style><defs>${icons}</defs>${bar}${chips}</svg>`
  )
}

/** The words "Up next" draws, for a reader that can't see it. */
export function upNextAlt(snapshot: Snapshot): string {
  if (snapshot.groups.length === 0) return 'Up next: no groups yet'
  return `Up next: ${snapshot.groups.map(chipWords).join('; ')}`
}

/** One stop of the level slider: its dot and its label, lit when chosen. */
export function levelStopSvg(index: number, isOn: boolean): string {
  const stop = LEVELS[index]!
  const dot = isOn
    ? `<circle cx="32" cy="10" r="9" fill="${stop.color}" opacity=".18"/><circle cx="32" cy="10" r="6" fill="${stop.color}"/>`
    : `<circle cx="32" cy="10" r="4" fill="#ffffff" stroke="${stop.color}" stroke-width="1.5" stroke-opacity=".75"/>`
  const left = index === 0 ? '' : `<line x1="0" y1="10" x2="22" y2="10" stroke="${stop.color}" stroke-width="2" stroke-opacity=".5"/>`
  const right = index === LEVELS.length - 1 ? '' : `<line x1="42" y1="10" x2="64" y2="10" stroke="${stop.color}" stroke-width="2" stroke-opacity=".5"/>`
  const weight = isOn ? ' font-weight="500"' : ''
  const fill = isOn ? stop.color : '#6b6a66'
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36" width="64" height="36">` +
    `<style>text{font-family:system-ui,sans-serif}</style>${left}${right}${dot}` +
    `<text x="32" y="31" font-size="11" text-anchor="middle" fill="${fill}"${weight}>${esc(stop.label)}</text></svg>`
  )
}

/** The band's dots: one per piece, in its state's colour, as SVG. */
export function dotsSvg(runs: readonly Run[]): string {
  const w = Math.max(6, runs.length * 7)
  const dots = runs
    .map((run, i) => `<circle cx="${3 + i * 7}" cy="3" r="2.5" fill="${COLOR[run.state]}"/>`)
    .join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} 6" width="${w}" height="6">${dots}</svg>`
}
