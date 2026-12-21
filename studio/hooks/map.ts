// The studio map and the pane's other drawings, as SVG text: pure
// functions of the snapshot, laid out as pane-v4.html shows. Today's goal
// glows at the hub, ringed by one segment per piece in its state's colour;
// a room per group with a piece on the map sits around it; pixel
// workers sit at desks in each room, each state in its pose, and a piece
// with no session at work is an empty desk with its state's mark; a dashed
// thread joins two runs that talk. The legend of every emote is drawn
// under it, as fixed-size items like the chips (`legendItems`).

import { COLOR, LEGEND, LEVELS, TALK, atWork, countStates, groupName, runName } from './model'
import type { Group, Run, RunState, Snapshot, Thread } from './model'
import { SPRITE_CSS, SYMBOLS } from './sprites'

/** The map's width, in its own units. */
export const WIDTH = 336

/** The least a room is tall: its name row, room over the heads for an emote, one row of desks at full size. */
const ROOM_HEIGHT = 114

/**
 * The smallest a desk's button is drawn, in CSS pixels, across and down
 * (0153): at every width the map is drawn at, from `MAP_MIN` up, a desk
 * keeps a size a pointer can hit. A room whose desks don't fit one row at
 * that size puts them on more rows and grows taller.
 */
export const MIN_DESK = 32

/** A desk at full size, in map units: a worker's sprite is 68 across and 56 down, an empty desk 44 down. */
const DESK = { w: 68, person: 56, empty: 44 }

/** The room a row of desks keeps over a full-size body for its emote, and under it to the row's foot. */
const ROW = { emote: 22, foot: 6 }

/** The room a room keeps at its left and right of its desks. */
const PAD = 4

/** The gap between two rooms, across and down. */
const GAP = 8

/** The narrowest a room is laid, whatever it holds: its icon and a few characters of its name. */
const ROOM_MIN = 64

/**
 * A landed crate (0153): at most `w` wide (its height is 1.25 of its
 * width), at most `share` of the smallest worker body in its room down,
 * never drawn narrower than `min` (it folds into the count), and at most
 * `most` of them drawn.
 */
const CRATE = { w: 20, share: 0.7, min: 6, most: 4 }

/**
 * How far in from the map's edges the rooms are laid (0119): a room's
 * 1-unit border is drawn centred on its box's edge, so a box flush with the
 * map's edge would lose half its border to the drawing's own edge.
 */
const INSET = 1

/** The room's name: its first line's baseline, the line height, and the room it leaves at its left and right. */
const NAME = { baseline: 16, line: 13, left: 23, right: 6 }

/**
 * How much wider than `charWidth`'s estimate a name's 11-unit text may
 * draw (0119): a name is wrapped as if each character were this much
 * wider, so a font a little wider than the estimate still fits its room.
 */
const NAME_SLACK = 1.15

/** The narrowest the map is drawn when the pane says nothing of its width, in CSS pixels. */
export const MAP_MIN = 240

/**
 * The CSS pixels the map leaves at the pane's right (0119): the pane's
 * scrollbar, which the desktop draws inside the body once the pane is
 * taller than its seat and which `bodyColumns` doesn't take off, and the
 * rounding of a column's width. Without it the right-hand rooms ran past
 * the pane's edge (Nick's review, 2026-12-19).
 */
export const RIGHT_MARGIN = 16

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

/**
 * A landed piece: the sketch's crate with a check mark centred over it
 * (Nick's review: the sketch's own landed emote has its check off centre).
 */
export const LANDED =
  '<symbol id="shuyi-landed" viewBox="0 0 12 15">' +
  '<use href="#chibi-crate" x="0" y="4" width="12" height="11"/>' +
  '<path d="M3.5 2.5l2 2 3-3.5" fill="none" stroke="#2C2C2A" stroke-width="2.6" stroke-linecap="square"/>' +
  '<path d="M3.5 2.5l2 2 3-3.5" fill="none" stroke="#97C459" stroke-width="1.2" stroke-linecap="square"/>' +
  '</symbol>'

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
export type Room = { name: string; line: string | null; runs: Run[]; index: number }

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
  // A group with no piece on the map draws no room (0156: Nick saw an
  // empty room); an empty board (0110, no course in force) still draws
  // its one room, with no one in it, ready for a course to start.
  // Each keeps its group's index, so its colour still matches its chip.
  const kept = list.filter(r => r.runs.length > 0)
  if (kept.length === 0) return [{ name: groupName(null), line: null, runs: [], index: 0 }]
  return kept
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
export function workerWords(run: Run): string {
  return run.reason === null ? runName(run) : `${runName(run)}: ${run.reason}`
}

/** A box on the map, in its own units. */
export type Box = { x: number; y: number; w: number; h: number }

/** A room's name as drawn (0119): its lines, wrapped to the room's width, and the foot of its row. */
type Label = { lines: string[]; bottom: number }

/** About how wide `text` draws at the map's 11-unit name size, with `NAME_SLACK`'s margin. */
export function nameTextWidth(text: string): number {
  return [...text].reduce((sum, c) => sum + charWidth(c), 0) * NAME_SLACK
}

/**
 * A room's name wrapped into lines of at most `width` units (0119): at
 * spaces, and a word longer than a line broken where it must be. Never
 * clipped: a name too long for one line takes more, and its room grows.
 */
export function nameLines(name: string, width: number): string[] {
  const lines: string[] = []
  let line = ''
  for (const word of name.split(/\s+/).filter(w => w !== '')) {
    const joined = line === '' ? word : `${line} ${word}`
    if (nameTextWidth(joined) <= width) {
      line = joined
      continue
    }
    if (line !== '') lines.push(line)
    line = ''
    // A word wider than a line on its own, broken by characters.
    let rest = word
    while (nameTextWidth(rest) > width && rest.length > 1) {
      let cut = 1
      while (cut < rest.length && nameTextWidth(rest.slice(0, cut + 1)) <= width) cut++
      lines.push(rest.slice(0, cut))
      rest = rest.slice(cut)
    }
    line = rest
  }
  if (line !== '' || lines.length === 0) lines.push(line)
  return lines
}

/**
 * The units across a room `w` wide that its name's lines may take, beside
 * a title-bar badge `badge` units wide (0161), so the name never runs under it.
 */
export function nameWidth(w: number, badge = 0): number {
  return Math.max(1, w - NAME.left - NAME.right - badge)
}

/** A title-bar pill's sizes (0161): its height, its padding, a digit's width at its 9-unit font, and the gaps. */
const PILL = { h: 12, pad: 3, digit: 5.5, gap: 2, before: 3, top: 6 }

/** One pill of a room's title-bar badge (0161): what it counts, as drawn, its colour and its box. */
export type Pill = { count: number; text: string; color: string; words: string; box: Box }

/** A badge count as drawn (0161): digits, "99+" past 99. */
export function pillText(count: number): string {
  return count > 99 ? '99+' : String(count)
}

/**
 * The pills of a room's title-bar badge (0161), right-aligned at x 0: the
 * workers at work, then those that need you; a count of 0 draws no pill.
 */
function badgePills(r: Room): Pill[] {
  const counts = countStates(r.runs)
  const want: [number, string, string][] = [
    [counts.working, COLOR.working, 'at work'],
    [counts['needs-you'], COLOR['needs-you'], counts['needs-you'] === 1 ? 'needs you' : 'need you'],
  ]
  const pills: Pill[] = []
  let right = 0
  for (const [count, color, what] of want.filter(([c]) => c > 0).reverse()) {
    const text = pillText(count)
    const w = 2 * PILL.pad + text.length * PILL.digit
    pills.unshift({ count, text, color, words: `${count} ${what}`, box: { x: right - w, y: PILL.top, w, h: PILL.h } })
    right -= w + PILL.gap
  }
  return pills
}

/** The units a room's badge takes off its name's width (0161): its pills and the gap before them, 0 for none. */
export function badgeWidth(r: Room): number {
  const pills = badgePills(r)
  return pills.length === 0 ? 0 : -pills[0].box.x + PILL.before
}

/**
 * One worker at its desk, as the map places it (ticket 0086): its run, its
 * place among the room's desks, its body, the emote over its head (none
 * while at work) and its hit area, the worker's whole slot, one worker
 * wide from under the room's name to the room's floor. The drawing and
 * the pane's buttons both read it, so a click lands on the worker drawn.
 * `desk` is a piece with no session at work (0089): its body is an empty
 * desk, never a person, its state's mark over it.
 */
export type PlacedWorker = { item: string; run: Run; slot: number; body: Box; emote: Box | null; hit: Box; desk: boolean }

/**
 * One room as the map places it: its box, where its floor starts, its
 * workers at desks and its landed crates, with how many landed pieces
 * have no crate drawn (`more`).
 */
export type PlacedRoom = { room: Room; box: Box; label: Label; floor: number; workers: PlacedWorker[]; crates: { run: Run; box: Box }[]; more: number; badge: Pill[] }

/**
 * The least a desk's slot is, in map units (0153), on a map drawn
 * `mapWidth` CSS pixels wide and about `mapHeight` tall: `MIN_DESK`,
 * and what a button loses to its Box, which spans whole percent of the map
 * rounded down and whole pixels (`hitButtons`). A map drawn narrower than
 * `MAP_MIN` keeps `MAP_MIN`'s sizes: nothing is promised under it.
 * `desk` is `MIN_DESK` itself in map units: a worker at the least size.
 */
type Least = { w: number; h: number; desk: number }

function leastDesk(mapWidth: number, mapHeight: number): Least {
  const px = Math.max(mapWidth, MAP_MIN)
  const unit = WIDTH / px
  return { w: (MIN_DESK + 2 + px / 100) * unit, h: (MIN_DESK + 2 + mapHeight / 100) * unit, desk: MIN_DESK * unit }
}

/** How a room's desks are set out: so many to a row, on so many rows, each `ww` wide and its row `rowH` tall at least. */
type Desks = { count: number; perRow: number; rows: number; ww: number; rowH: number }

/** A crate's width beside desks `ww` wide, the smallest body among them a person's or an empty desk's. */
function crateWidth(ww: number, isEmptyDesk: boolean, share: number): number {
  const body = ((isEmptyDesk ? DESK.empty : DESK.person) * ww) / DESK.w
  return Math.min(CRATE.w, ww, (share * body) / 1.25)
}

/**
 * Sets out the desks of a room `w` wide (0153): as many to a row as fit
 * at the least width or more, on as many rows as that takes, the rows
 * evenly filled. The desks come first: only where they leave no room for
 * one crate do they give some up, and never under the least.
 */
function setDesks(r: Room, w: number, least: Least): Desks {
  const desk = r.runs.filter(atDesk)
  const avail = w - 2 * PAD
  if (desk.length === 0) return { count: 0, perRow: 0, rows: 0, ww: 0, rowH: 0 }
  const fit = Math.max(1, Math.min(desk.length, Math.floor(avail / least.w + 1e-9)))
  const rows = Math.ceil(desk.length / fit)
  const perRow = Math.ceil(desk.length / rows)
  let ww = Math.min(DESK.w, avail / perRow)
  if (r.runs.some(run => run.state === 'landed')) {
    const column = crateWidth(ww, desk.some(run => !atWork(run)), CRATE.share) + 1
    if (avail - perRow * ww < column) {
      const strip = Math.min(column, avail - perRow * Math.min(ww, least.w))
      if (strip >= CRATE.min + 1) ww = (avail - strip) / perRow
    }
  }
  const s = ww / DESK.w
  return { count: desk.length, perRow, rows, ww, rowH: Math.max(least.h, (DESK.person + ROW.emote) * s + ROW.foot + 2) }
}

/** The foot of a room's name row, down from the room's top, for a name of `lines` lines. */
function headHeight(lines: number): number {
  return 20 + NAME.line * (lines - 1)
}

/**
 * How tall a room `w` wide must be: its name and its rows of desks, and
 * never under `ROOM_HEIGHT` for its name, a least row more for each row
 * of desks after the first, so a room that wraps is taller than one that
 * doesn't.
 */
function roomNeed(r: Room, w: number, least: Least): number {
  const lines = nameLines(r.name, nameWidth(w, badgeWidth(r))).length
  const desks = setDesks(r, w, least)
  return Math.max(
    ROOM_HEIGHT + NAME.line * (lines - 1) + Math.max(0, desks.rows - 1) * least.h,
    headHeight(lines) + desks.rows * desks.rowH + 2,
  )
}

/** Each emote's anchor over the worker (its centre across, in a worker's 68 units) and its size. */
const EMOTE: Partial<Record<RunState, [number, number, number]>> = {
  'needs-you': [51, 18, 20],
  waiting: [36, 14, 18],
  snag: [36, 26, 22],
}

/** An empty desk's mark sits centred over it (a worker's 68 units across). */
const DESK_MARK = 34

/**
 * Places the worker in `slot` of a room at `box`: its desk in its row,
 * the rows sharing the room from under its name to its foot, each `rowH`
 * tall. Its hit area is its whole slot, so slots tile the room's rows.
 */
function placeWorker(run: Run, slot: number, box: Box, label: Label, desks: Desks, rowH: number): PlacedWorker {
  const ww = desks.ww
  const x = box.x + PAD + (slot % desks.perRow) * ww
  const top = label.bottom + Math.floor(slot / desks.perRow) * rowH
  const s = ww / DESK.w
  // A person is 34 by 28 sprite pixels, an empty desk 34 by 22: the desk
  // stands on the person's floor line (0089).
  const desk = !atWork(run)
  const tall = (desk ? DESK.empty : DESK.person) * s
  const body = { x, y: top + rowH - ROW.foot - tall, w: ww, h: tall }
  const anchor = EMOTE[run.state]
  // An emote sits just over its worker's head (or raised hand), or centred
  // over an empty desk, and never higher than the top of its row: the foot
  // of the room's name row, for the first (Nick's review).
  const emote =
    anchor === undefined
      ? null
      : {
          x: x + (desk ? DESK_MARK : anchor[0]) * s - (anchor[1] * s) / 2,
          y: Math.max(top + 1, body.y - anchor[2] * s - 1),
          w: anchor[1] * s,
          h: anchor[2] * s,
        }
  const hit = { x, y: top, w: ww, h: rowH }
  return { item: run.item, run, slot, body, emote, hit, desk }
}

/** The mark of `state` over a worker or an empty desk, at `e`. */
function mark(state: RunState, e: Box): string {
  switch (state) {
    case 'needs-you':
      return `<use class="chibi-bob" href="#chibi-em-needs" x="${n(e.x)}" y="${n(e.y)}" width="${n(e.w)}" height="${n(e.h)}"/>`
    case 'waiting':
      return `<g transform="translate(${n(e.x)} ${n(e.y)})"><use class="chibi-turn" href="#chibi-em-wait" width="${n(e.w)}" height="${n(e.h)}"/></g>`
    case 'snag':
      return `<use class="chibi-drift" href="#chibi-em-snag" x="${n(e.x)}" y="${n(e.y)}" width="${n(e.w)}" height="${n(e.h)}"/>`
    default:
      return ''
  }
}

/** Each state's screen colour at a desk: its own, but waiting's darker amber. */
function screen(state: RunState): string {
  return state === 'waiting' ? '#854F0B' : COLOR[state]
}

/**
 * A piece at a desk with no session at work (0089): an empty desk in its
 * state's colour, never a person, with its state's mark over it.
 */
function emptyDesk(placed: PlacedWorker): string {
  const { run, body, emote } = placed
  const { x, y, w, h } = body
  return (
    `<g style="color:${COLOR[run.state]};--chibi-screen:${screen(run.state)}"><title>${esc(workerWords(run))}</title>` +
    `<use href="#chibi-desk" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
    (emote === null ? '' : mark(run.state, emote))
  )
}

/** One worker at its desk, in its state's pose and colour, where `placed` puts it. */
function worker(placed: PlacedWorker): string {
  if (placed.desk) return emptyDesk(placed)
  const { run, slot, body, emote } = placed
  const { x, y, w, h } = body
  const title = `<title>${esc(workerWords(run))}</title>`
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
    case 'needs-you':
      return (
        `<g style="color:${COLOR['needs-you']};--chibi-screen:${screen('needs-you')}">${title}` +
        `<use href="#chibi-w5-needs" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        mark('needs-you', emote!)
      )
    case 'waiting':
      return (
        `<g style="color:${COLOR.waiting};--chibi-screen:${screen('waiting')}">${title}` +
        `<use href="#chibi-w3-wait" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        mark('waiting', emote!)
      )
    case 'snag':
      return (
        `<g style="color:${COLOR.snag};--chibi-screen:${screen('snag')}">${title}` +
        `<use href="#chibi-w1-snag" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>` +
        mark('snag', emote!)
      )
    default:
      return ''
  }
}

/**
 * Places a room at `box`: its workers at desks first, then its landed
 * crates in the width the desks leave at the room's right (0153). A crate
 * is never wider nor taller than the smallest worker body in the room (a
 * worker at the least size, in a room with none); with little room the
 * crates shrink, then stack, and those that still don't fit are counted
 * in `more`. No crate lies under a desk's hit area.
 */
function placeRoom(r: Room, box: Box, least: Least): PlacedRoom {
  const { x, y, w, h } = box
  const lines = nameLines(r.name, nameWidth(w, badgeWidth(r)))
  const badge = badgePills(r).map(p => ({ ...p, box: { ...p.box, x: x + w - NAME.right + p.box.x, y: y + p.box.y } }))
  const label: Label = { lines, bottom: y + headHeight(lines.length) }
  const desk = r.runs.filter(atDesk)
  const landed = r.runs.filter(run => run.state === 'landed')
  const desks = setDesks(r, w, least)
  const foot = y + h - 2
  const rowH = desks.rows === 0 ? 0 : (foot - label.bottom) / desks.rows
  const workers = desk.map((run, slot) => placeWorker(run, slot, box, label, desks, rowH))
  // The floor starts behind the first row's workers and runs to the room's foot.
  const floor = desks.rows === 0 ? y + h - 34 : label.bottom + rowH - 32
  const strip = w - 2 * PAD - desks.perRow * desks.ww
  const ideal =
    desks.count === 0 ? crateWidth(least.desk, false, 1) : crateWidth(desks.ww, workers.some(p => p.desk), CRATE.share)
  const crateW = Math.min(ideal, strip - 1)
  const crates: { run: Run; box: Box }[] = []
  if (landed.length > 0 && crateW >= CRATE.min) {
    const crateH = crateW * 1.25
    const columns = Math.max(1, Math.floor(strip / (crateW + 1) + 1e-9))
    // Under the "+n landed" line, down to the room's foot.
    const levels = Math.max(1, Math.floor((y + h - 6 - (label.bottom + 14)) / (crateH + 1) + 1e-9))
    const count = Math.min(landed.length, CRATE.most, columns * levels)
    const across = Math.min(columns, count)
    landed.slice(0, count).forEach((run, i) => {
      const [column, level] = [i % across, Math.floor(i / across)]
      crates.push({
        run,
        box: { x: x + w - PAD - (across - column) * (crateW + 1), y: y + h - 6 - crateH - level * (crateH + 1), w: crateW, h: crateH },
      })
    })
  }
  return { room: r, box, label, floor, workers, crates, more: landed.length - crates.length, badge }
}

/** A room, its workers and its landed crates, as `placed` puts them. */
function room(placed: PlacedRoom): string {
  const { room: r, box } = placed
  const style = roomStyle(r.index)
  const { x, y, w, h } = box
  const floorY = placed.floor
  const floorH = y + h - floorY
  let out =
    `<g><title>${esc(roomWords(r))}</title>` +
    `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" rx="8" fill="${style.wall}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="${n(floorH)}" rx="8" fill="${style.floor}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="10" fill="${style.floor}"/>` +
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="2" fill="${style.edge}" opacity=".5"/>` +
    `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" rx="8" fill="none" stroke="${style.edge}"/>` +
    `<use href="#${style.icon}" x="${n(x + 7)}" y="${n(y + 6)}" width="12" height="12"/>` +
    placed.label.lines
      .map(
        (line, i) =>
          `<text x="${n(x + NAME.left)}" y="${n(y + NAME.baseline + NAME.line * i)}" font-size="11" font-weight="500" fill="${style.text}">${esc(line)}</text>`,
      )
      .join('') +
    '</g>'
  for (const pill of placed.badge) {
    const b = pill.box
    out +=
      `<g><title>${esc(pill.words)}</title>` +
      `<rect x="${n(b.x)}" y="${n(b.y)}" width="${n(b.w)}" height="${n(b.h)}" rx="${n(b.h / 2)}" fill="${pill.color}"/>` +
      `<text x="${n(b.x + b.w / 2)}" y="${n(b.y + 9)}" font-size="9" font-weight="600" fill="#FFFFFF" text-anchor="middle">${esc(pill.text)}</text></g>`
  }
  for (const placedWorker of placed.workers) out += worker(placedWorker)
  for (const crate of placed.crates) {
    const c = crate.box
    out += `<use href="#shuyi-landed" x="${n(c.x)}" y="${n(c.y)}" width="${n(c.w)}" height="${n(c.h)}"><title>${esc(runName(crate.run))}</title></use>`
  }
  if (placed.more > 0) {
    out += `<text x="${n(x + w - 6)}" y="${n(placed.label.bottom + 10)}" font-size="9" fill="${style.text}" text-anchor="end">+${placed.more} landed</text>`
  }
  return out
}

/** The hub's outer radius: its dark disc, which its glowing ring fills to the edge. */
export const HUB_R = 37

/** The units between the hub's ring and the rooms above and below it (0119): a few px at any pane width. */
export const HUB_GAP = 5

/** The hub: one ring segment per piece in its state's colour, and the count. */
function hub(snapshot: Snapshot, cx: number, cy: number): string {
  const runs = snapshot.runs
  const r = 29
  const c = 2 * Math.PI * r
  let out =
    `<circle cx="${cx}" cy="${cy}" r="${HUB_R}" fill="#2C2C2A"/>` +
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
  // The curve's highest point; the bubble sits on it, not across it.
  const apex = (y1 + y2 + 6 * top) / 8
  const unread = t.unread > 0 ? ` (${t.unread} unread)` : ''
  return (
    `<path class="th" d="M${n(x1)} ${n(y1)} C${n(x1)} ${n(top)} ${n(x2)} ${n(top)} ${n(x2)} ${n(y2)}" fill="none" ` +
    `stroke="${TALK}" stroke-width="1.5" stroke-dasharray="4 4"><title>${esc(`${runName(a)} is talking with ${runName(b)}${unread}`)}</title></path>` +
    `<circle cx="${n(x1)}" cy="${n(y1)}" r="2" fill="${TALK}"/><circle cx="${n(x2)}" cy="${n(y2)}" r="2" fill="${TALK}"/>` +
    `<use class="chibi-bob" href="#chibi-em-talk" x="${n((x1 + x2) / 2 - 9)}" y="${n(apex - 17)}" width="18" height="16"/>`
  )
}

/**
 * The snapshot as the map draws it just after a refused edit of this
 * session's (0080): its own run (`me`), while at work, waits, in the
 * waiting pose and amber. A refused check claims nothing and writes no
 * journal event, so the CLI still says `working`; a needs-you or a snag
 * outranks waiting and stays as it is.
 */
export function afterRefusal(snapshot: Snapshot): Snapshot {
  const me = snapshot.me
  if (me === null || me === undefined) return snapshot
  return {
    ...snapshot,
    runs: snapshot.runs.map(run => (run.item === me && run.state === 'working' ? { ...run, state: 'waiting' } : run)),
  }
}

/** One row of rooms: its rooms, each one's width, and the height they share. */
type Band = { rooms: Room[]; widths: number[]; h: number }

/** The units across the map that a row of `count` rooms shares, its gaps taken off. */
function bandRoom(count: number): number {
  return WIDTH - 2 * INSET - GAP * Math.max(0, count - 1)
}

/**
 * The width a room asks of its row (0153): its desks on one row at the
 * least width, and its name's longest word on one line, never under
 * `ROOM_MIN` nor over the map. A room of many desks asks the whole row,
 * and wraps them.
 */
function roomWant(r: Room, least: Least): number {
  const desks = r.runs.filter(atDesk).length
  const word = Math.max(0, ...r.name.split(/\s+/).map(nameTextWidth))
  return Math.min(bandRoom(1), Math.max(ROOM_MIN, NAME.left + NAME.right + badgeWidth(r) + word + 1, 2 * PAD + Math.max(1, desks) * least.w))
}

/**
 * The width a room asks so its name takes at most `lines` lines beside
 * its badge (0161), never under `roomWant`: the least units its name's
 * lines need, found by halving.
 */
function roomWantLines(r: Room, least: Least, lines: number): number {
  const fixed = NAME.left + NAME.right + badgeWidth(r) + 1
  let [lo, hi] = [0, nameTextWidth(r.name) + 1]
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2
    if (nameLines(r.name, mid).length <= lines) hi = mid
    else lo = mid
  }
  return Math.max(roomWant(r, least), Math.min(bandRoom(1), fixed + hi))
}

/** Whether `list` fits one row of rooms, each at the width it asks. */
function fitsBand(list: Room[], least: Least): boolean {
  // A room counts at the width its name needs on two lines (0161), so a
  // long name moves to a row with room rather than going one word a line.
  return list.reduce((sum, r) => sum + roomWantLines(r, least, 2), 0) <= bandRoom(list.length) + 1e-9
}

/**
 * The rooms in rows (0153), in the conductor's order: as few rows as hold
 * every room at the width it asks, and two at least for two rooms or more
 * (one above the hub, one below, as before). The rooms are spread evenly
 * over the rows where that fits, else each row takes the rooms it can.
 */
function intoBands(list: Room[], least: Least): Room[][] {
  const greedy: Room[][] = []
  for (const r of list) {
    const last = greedy[greedy.length - 1]
    if (last !== undefined && fitsBand([...last, r], least)) last.push(r)
    else greedy.push([r])
  }
  const count = Math.max(greedy.length, Math.min(2, list.length))
  const per = Math.ceil(list.length / count)
  const even: Room[][] = []
  for (let i = 0; i < list.length; i += per) even.push(list.slice(i, i + per))
  return even.every(chunk => fitsBand(chunk, least)) ? even : greedy
}

/**
 * One row of rooms, each as wide as the work it holds (its share of the
 * row by desk count), but none narrower than it asks: the rooms that
 * would be take what they ask, and the others share the rest. Each is as
 * tall as the row's tallest needs (0119: one line more of name, one line
 * taller; 0153: one row more of desks, one row taller).
 */
function band(list: Room[], least: Least): Band {
  // A room is never so narrow that a worker's emote covers its name.
  const weights = list.map(r => Math.max(1.4, r.runs.filter(atDesk).length + 0.35 * r.runs.filter(run => run.state === 'landed').length))
  // A room asks for its name on two lines where the row has the room,
  // then on one, else only its longest word (0161): a badge never leaves
  // a name one word to a line beside empty space.
  const room = bandRoom(list.length)
  const wants = list.map(r => roomWant(r, least))
  for (const lines of [2, 1]) {
    list.forEach((r, i) => {
      const ask = roomWantLines(r, least, lines)
      if (wants.reduce((sum, w) => sum + w, 0) - wants[i]! + ask <= room + 1e-9) wants[i] = Math.max(wants[i]!, ask)
    })
  }
  const held = list.map(() => false)
  let widths = wants
  for (let pass = 0; pass <= list.length; pass++) {
    const rest = bandRoom(list.length) - wants.reduce((sum, want, i) => sum + (held[i] ? want : 0), 0)
    const sum = weights.reduce((total, weight, i) => total + (held[i] ? 0 : weight), 0)
    widths = wants.map((want, i) => (held[i] ? want : (rest * weights[i]!) / sum))
    const short = widths.findIndex((width, i) => !held[i] && width < wants[i]! - 1e-9)
    if (short < 0) break
    held[short] = true
  }
  const h = Math.max(...list.map((r, i) => roomNeed(r, widths[i]!, least)))
  return { rooms: list, widths, h }
}

/** The boxes of a row of rooms at `y`, inside the map's width with its inset. */
function bandBoxes(b: Band, y: number): [Room, Box][] {
  let x = INSET
  return b.rooms.map((r, i) => {
    const w = b.widths[i]!
    const box: Box = { x, y, w, h: b.h }
    x += w + GAP
    return [r, box]
  })
}

/**
 * Where the map's parts go, for desks no smaller than `least`: the rows
 * of rooms, half of them (the first, for an odd count) above the hub and
 * the rest below it, and the map's height.
 */
function stack(list: Room[], least: Least) {
  const bands = intoBands(list, least).map(chunk => band(chunk, least))
  const above = Math.ceil(bands.length / 2)
  const boxes: [Room, Box][] = []
  // Room above the top rooms for a thread's arc and its bubble.
  let y = 38
  bands.slice(0, above).forEach((b, i) => {
    if (i > 0) y += GAP
    boxes.push(...bandBoxes(b, y))
    y += b.h
  })
  // The hub's ring a few units clear of the rooms above and below it
  // (0119: they shared a border).
  const hubY = y + HUB_R + HUB_GAP
  y = hubY + HUB_R + HUB_GAP
  bands.slice(above).forEach((b, i) => {
    if (i > 0) y += GAP
    boxes.push(...bandBoxes(b, y))
    y += b.h
  })
  const roomsEnd = bands.length > above ? y : hubY + 40
  return { boxes, hubY, height: roomsEnd + 2 }
}

/**
 * The map's arrangement on a map drawn `mapWidth` CSS pixels wide
 * (0153). A desk's least height in map units depends a little on the
 * map's height in pixels (a button loses up to a percent of it), which
 * depends on the desks' rows: settled in a few passes, the height only
 * ever growing.
 */
function arrange(snapshot: Snapshot, mapWidth: number) {
  const list = rooms(snapshot)
  let tall = 0
  for (let pass = 0; ; pass++) {
    const least = leastDesk(mapWidth, tall)
    const made = stack(list, least)
    const px = Math.round((mapWidth * made.height) / WIDTH)
    if (px <= tall || pass >= 8) return { ...made, least }
    tall = px
  }
}

/** What the map says, for a reader that can't see it. */
export function mapAlt(snapshot: Snapshot): string {
  const head = `Studio map: ${countStates(snapshot.runs).landed} of ${snapshot.runs.length} pieces landed`
  return [head, ...rooms(snapshot).map(roomWords)].join('; ')
}

/** How tall the map is for each unit of its width, drawn `mapWidth` CSS pixels wide. */
export function mapAspect(snapshot: Snapshot, mapWidth: number): number {
  return arrange(snapshot, mapWidth).height / WIDTH
}

/**
 * The map's layout (ticket 0086): its size in its own units, the hub, and
 * each room with its workers at desks. `mapSvg` draws only from it, and
 * the pane places each worker's button from it, so the two never differ.
 */
export type MapPlace = { width: number; height: number; hubY: number; rooms: PlacedRoom[] }

/**
 * Where everything on the map goes, a pure function of the snapshot and
 * of the width the map is drawn at, in CSS pixels (0153: as `mapWidthFor`
 * gives it), which sets the least size of a desk.
 */
export function placeMap(snapshot: Snapshot, mapWidth: number): MapPlace {
  const { boxes, hubY, height, least } = arrange(snapshot, mapWidth)
  return { width: WIDTH, height, hubY, rooms: boxes.map(([r, box]) => placeRoom(r, box, least)) }
}

/** Each worker at a desk and its hit area, in the map's own units: what the pane lays a button over. */
export function hitMap(snapshot: Snapshot, mapWidth: number): { item: string; hit: Box }[] {
  return placeMap(snapshot, mapWidth).rooms.flatMap(r => r.workers.map(w => ({ item: w.item, hit: w.hit })))
}

/** About how many CSS pixels one of the pane's columns is on the desktop (a ruler in the pane: 83 columns, about 630 pixels). */
export const PX_PER_COLUMN = 7.5

/**
 * The map's width in CSS pixels for a pane body `bodyColumns` wide
 * (0119): the body's width less `RIGHT_MARGIN`, so every room, its border
 * included, lies inside the pane at any width; `MAP_MIN` only when the
 * pane says nothing of its width. The slider takes the same width.
 */
export function mapWidthFor(bodyColumns: number | undefined): number {
  if (bodyColumns === undefined || bodyColumns <= 0) return MAP_MIN
  return Math.max(1, Math.floor(bodyColumns * PX_PER_COLUMN) - RIGHT_MARGIN)
}

/** The narrowest a hover card is drawn, in columns, its border and padding included. */
export const HOVER_MIN = 12

/** A worker's words on its hover card (0086): its map title's, and its state's legend words. */
export function hoverWords(run: Run): string {
  const state = LEGEND.find(([s]) => s === run.state)?.[1] ?? run.state
  return `${workerWords(run)} · ${state}`
}

/**
 * One worker's button over the map (0086), placed by percentages of the
 * map so it holds at any width: a Box from the map's top-left to the far
 * corner of the worker's hit area (`span`), in whole percentages, the only
 * kind a Box takes, rounded down so the button never reaches past its
 * worker's slot; the card at that corner, in CSS pixels, back to the hit
 * area's near edges; and the hover card's side and its offset in columns
 * from the card, one clear column away, and its width in columns: the
 * words' or the room the map leaves on that side, whichever is less.
 */
export type HitButton = {
  item: string
  run: Run
  span: { width: string; height: string }
  card: { width: number; height: number }
  hover: { side: 'left' | 'right'; offset: number; width: number; words: string }
}

/** A share of the map in whole percent, rounded down (a Box takes `/^\d{1,3}%$/`). */
function percent(part: number, whole: number): number {
  return Math.max(0, Math.min(100, Math.floor((100 * part) / whole + 1e-9)))
}

/**
 * The buttons over a map drawn `mapWidth` by `mapHeight` CSS pixels, one
 * per worker or desk that `pressable` allows (a worker to open, or a
 * snag's empty desk, 0089), in the order they are painted: farthest from
 * the map's top-left first (the lower row of rooms, then the room at the
 * right, then in a room its lower row of desks, then the desk at the
 * right), so no Box, which takes the pointer over all it spans, covers a
 * button painted before it.
 */
export function hitButtons(snapshot: Snapshot, mapWidth: number, mapHeight: number, pressable: (run: Run) => boolean): HitButton[] {
  const place = placeMap(snapshot, mapWidth)
  const [kx, ky] = [mapWidth / place.width, mapHeight / place.height]
  const columns = mapWidth / PX_PER_COLUMN
  return place.rooms
    .flatMap(r => r.workers.map(w => ({ ...w, box: r.box })))
    .filter(w => pressable(w.run))
    .sort((a, b) => b.box.y - a.box.y || b.box.x - a.box.x || b.hit.y - a.hit.y || b.hit.x - a.hit.x)
    .map(({ item, run, hit }) => {
      const [across, down] = [percent(hit.x + hit.w, place.width), percent(hit.y + hit.h, place.height)]
      const card = {
        width: Math.max(1, Math.floor((across * mapWidth) / 100 - hit.x * kx)),
        height: Math.max(1, Math.floor((down * mapHeight) / 100 - hit.y * ky)),
      }
      const words = hoverWords(run)
      // The card's border and padding, then the words on one line.
      const need = words.length + 4
      const left = (hit.x * kx) / PX_PER_COLUMN
      const right = columns - ((hit.x + hit.w) * kx) / PX_PER_COLUMN
      const side = right - 1 >= need || right >= left ? 'right' : 'left'
      const far = (across * mapWidth) / 100
      const offset = hoverOffset(side, hit, kx, far, card.width)
      // As wide as the words, or as the map leaves on its side, the words
      // wrapping (Nick's review: one line was cut off in a narrow pane).
      const start = side === 'right' ? far - card.width + offset * PX_PER_COLUMN : far - offset * PX_PER_COLUMN
      const room = Math.floor((side === 'right' ? mapWidth - start : start) / PX_PER_COLUMN)
      const width = Math.max(HOVER_MIN, Math.min(need, room))
      return {
        item,
        run,
        span: { width: `${across}%`, height: `${down}%` },
        card,
        hover: { side, offset, width, words },
      }
    })
}

/**
 * The hover card's offset in columns from the edge of its Box that it
 * counts from (`left` from the card's left edge, `right` from its right
 * edge, the card ending at `far`): past the far side of the worker's hit
 * area, and one clear column more, so the two never share a border.
 */
function hoverOffset(side: 'left' | 'right', hit: Box, kx: number, far: number, width: number): number {
  const reach = side === 'right' ? (hit.x + hit.w) * kx - (far - width) : far - hit.x * kx
  return Math.ceil(reach / PX_PER_COLUMN - 1e-9) + 1
}

/** The near-invisible card a worker's button holds (0081): one still rect at 0.01 opacity, which takes the press over its whole box. */
export function cardSvg(width: number, height: number): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}"><rect width="${width}" height="${height}" fill="#FFFFFF" fill-opacity="0.01"/></svg>`
}

/** The studio map, as one SVG document, laid out for the width it is drawn at in CSS pixels. */
export function mapSvg(snapshot: Snapshot, mapWidth: number): string {
  const place = placeMap(snapshot, mapWidth)
  const { height, hubY, rooms: placed } = place
  const cx = WIDTH / 2
  const boxes = new Map(placed.map(p => [p.room.name, p.box]))
  return (
    // Its own size, which the pane scales to the `width` the mod gives it,
    // the height following (the size probes, 2026-12-17).
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${n(height)}" width="${WIDTH}" height="${n(height)}">` +
    `<style>${SPRITE_CSS}${MAP_CSS}</style><defs>${SYMBOLS}${LANDED}</defs>` +
    placed.map(room).join('') +
    snapshot.threads.map(t => thread(t, snapshot.runs, boxes)).join('') +
    hub(snapshot, cx, hubY) +
    '</svg>'
  )
}

/** A chip's words: the group, how many of its pieces come next, and the conductor's line. */
export function chipWords(group: Group): string {
  const line = group.line === null ? '' : ` · ${group.line}`
  return `${groupName(group.name)} · ${group.ready + group.waiting} next${line}`
}

/** The groups with work to come, each with its room's index: one chip each. */
export function chips(snapshot: Snapshot): { group: Group; index: number }[] {
  return snapshot.groups
    .map((group, index) => ({ group, index }))
    .filter(({ group }) => group.ready + group.waiting > 0)
}

/** The bar's drawing's height: the 8 px bar and a 4 px gap under it. */
export const BAR_HEIGHT = 12

/**
 * The gap the pane lays between the "Up next" bar and its chips, in
 * cells down (0119): a fifth of the desktop's 20 px row, 4 px. Not a step
 * name: the smallest, `xs`, is no cells at all down on the terminal and
 * VS Code, and the test kit draws it so.
 */
export const NEXT_GAP = 0.2

/**
 * The gap between the rows of the "Up next" chips, and of the legend's
 * items, when they wrap, in cells down (0155): 4 px on the desktop, about
 * the gap between two chips side by side, so two rows never touch. Not a
 * step name, for `NEXT_GAP`'s reason.
 */
export const CHIP_ROW_GAP = 0.2

/**
 * The "Up next" bar: one segment per group with work to come, as wide as
 * its share. Laid out in percentages at a fixed height, so it stretches
 * with the pane while it stays as thick.
 */
export function nextBarSvg(snapshot: Snapshot): string {
  const next = snapshot.groups.map(g => g.ready + g.waiting)
  const total = next.reduce((a, b) => a + b, 0)
  let bar = '<rect x="0" y="0" width="100%" height="8" rx="4" fill="#D3D1C7" opacity=".4"/>'
  if (total > 0) {
    let at = 0
    snapshot.groups.forEach((g, i) => {
      const count = next[i] ?? 0
      if (count === 0) return
      const share = (100 * count) / total
      bar += `<svg x="${n(at)}%" y="0" width="${n(share)}%" height="8"><rect x="0" y="0" width="100%" height="8" rx="4" fill="${roomStyle(i).edge}"><title>${esc(chipWords(g))}</title></rect></svg>`
      at += share
    })
  }
  // 4 px under the bar, so the chips don't sit on it.
  return `<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="${BAR_HEIGHT}">${bar}</svg>`
}

/** About how wide a character of the chips' 11 px text draws. */
function charWidth(c: string): number {
  if (/[iljtf.,·:;'!|1 ]/.test(c)) return 3.3
  if (/[mwMW]/.test(c)) return 9
  if (/[A-Z]/.test(c)) return 7.2
  if (/[0-9]/.test(c)) return 6.2
  return 6
}

/** A chip's height, in CSS pixels. */
export const CHIP_HEIGHT = 18

/**
 * One chip: the room's icon and the chip's words on a rounded pill as
 * tall as its text. The words are set to the width the pill gives them
 * (`textLength`), so the pill ends where they do; the pane wraps the
 * chips by its width.
 */
export function chipSvg(group: Group, index: number): { source: string; width: number } {
  const style = roomStyle(index)
  const words = chipWords(group)
  const textWidth = Math.round([...words].reduce((sum, c) => sum + charWidth(c), 0))
  const width = 21 + textWidth + 7
  const symbol = SYMBOLS.match(new RegExp(`<symbol id="${style.icon}"[^]*?</symbol>`))?.[0] ?? ''
  const source =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${CHIP_HEIGHT}" width="${width}" height="${CHIP_HEIGHT}">` +
    `<defs>${symbol}</defs><rect width="${width}" height="${CHIP_HEIGHT}" rx="7" fill="${style.chip}"/>` +
    `<use href="#${style.icon}" x="5" y="3" width="12" height="12"/>` +
    `<text x="21" y="13" font-size="11" font-family="system-ui,sans-serif" fill="${style.ink}" textLength="${textWidth}" lengthAdjust="spacing">${esc(words)}</text></svg>`
  return { source, width }
}

/** The emote a state shows in the legend, with its size; a swatch where it has none. */
const EMOTES: Partial<Record<RunState, [string, number, number]>> = {
  'needs-you': ['chibi-em-needs', 9, 10],
  waiting: ['chibi-em-wait', 7, 9],
  snag: ['chibi-em-snag', 13, 11],
  landed: ['shuyi-landed', 10, 12.5],
}

/** One fixed-size legend item: an emote or a swatch, a count and its words. */
function legendItem(mark: string, markWidth: number, count: string, countColor: string, words: string, defs: string) {
  const countWidth = Math.round([...count].reduce((sum, c) => sum + charWidth(c), 0))
  const wordsWidth = Math.round([...words].reduce((sum, c) => sum + charWidth(c), 0))
  const x = markWidth + 5
  const width = x + countWidth + (count === '' ? 0 : 4) + wordsWidth + 2
  const countText =
    count === '' ? '' : `<text x="${x}" y="13" font-size="11" font-weight="500" fill="${countColor}" textLength="${countWidth}" lengthAdjust="spacing">${esc(count)}</text>`
  const wordsX = x + countWidth + (count === '' ? 0 : 4)
  const source =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${CHIP_HEIGHT}" width="${width}" height="${CHIP_HEIGHT}">` +
    `<style>text{font-family:system-ui,sans-serif}</style><defs>${defs}</defs>${mark}${countText}` +
    `<text x="${wordsX}" y="13" font-size="11" fill="#B4B2A9" textLength="${wordsWidth}" lengthAdjust="spacing">${esc(words)}</text></svg>`
  return { source, width, alt: count === '' ? words : `${count} ${words}` }
}

/**
 * The map's legend: every emote with how many pieces show it, then the
 * talking thread, each a fixed-size item (Nick's review: the legend keeps
 * its size as the map grows), which the pane wraps by its width.
 */
export function legendItems(snapshot: Snapshot): { source: string; width: number; alt: string }[] {
  const counts = countStates(snapshot.runs)
  const symbol = (id: string) =>
    id === 'shuyi-landed'
      ? `${SYMBOLS.match(/<symbol id="chibi-crate"[^]*?<\/symbol>/)?.[0] ?? ''}${LANDED}`
      : (SYMBOLS.match(new RegExp(`<symbol id="${id}"[^]*?</symbol>`))?.[0] ?? '')
  // Only the states some piece is in (0156), and "talking" only while
  // the map draws a thread: one whose two runs are both on it.
  const items = LEGEND.filter(([state]) => counts[state] > 0).map(([state, words]) => {
    const emote = EMOTES[state]
    const mark =
      emote === undefined
        ? `<rect x="2" y="5" width="8" height="8" rx="2" fill="${COLOR[state]}"/>`
        : `<use href="#${emote[0]}" x="0" y="${n((CHIP_HEIGHT - emote[2] * 1.4) / 2)}" width="${n(emote[1] * 1.4)}" height="${n(emote[2] * 1.4)}"/>`
    const markWidth = emote === undefined ? 10 : Math.ceil(emote[1] * 1.4)
    return legendItem(mark, markWidth, String(counts[state]), COLOR[state], words, emote === undefined ? '' : symbol(emote[0]))
  })
  const talk =
    `<use href="#chibi-em-talk" x="0" y="3" width="14" height="12"/>` +
    `<path d="M16 9h12" stroke="${TALK}" stroke-width="1.5" stroke-dasharray="3 2"/>`
  const talking = snapshot.threads.some(t => t.runs.every(item => snapshot.runs.some(run => run.item === item)))
  if (talking) items.push(legendItem(talk, 28, '', TALK, 'talking', symbol('chibi-em-talk')))
  return items
}

/** The slider's height, in CSS pixels: the track, the stops' labels, and the default's mark. */
export const SLIDER_HEIGHT = 46

/** The slider's track and knob, down from its top. */
export const TRACK_Y = 12

/**
 * A desktop cell's true width in CSS pixels, as the knob's region counts
 * cells (0099): measured against the drawing on Nick's desktop, where
 * ticks placed at 7.5 drifted 0.54% right of the stops they marked. The
 * map's buttons keep `PX_PER_COLUMN`, as they span whole percent.
 */
export const CELL_PX = 7.54

/** How far the knob's fill stops short of a stop's centre, in CSS pixels: past its ring. */
export const RING_GAP = 5.5

/**
 * One stop of the level slider (0099), as `sliderLayout` places it: its
 * centre on the track. The stops are spread evenly, so the nearest stop to
 * a point is the one whose quarter of the bar holds it.
 */
export type SliderStop = { word: string; label: string; color: string; x: number }

/**
 * The level slider's layout, `width` CSS pixels wide: the track, the
 * four stops and the knob on the level in force (`chosen`, its index),
 * marked when it is the default. The drawing (`sliderSvg`) and the
 * desktop's knob (`knobProps`, which its region draws) both read it, so the
 * knob lands on the stops drawn.
 */
export function sliderLayout(width: number, chosen: number, isDefault: boolean) {
  const stops: SliderStop[] = LEVELS.map((stop, i) => ({
    word: stop.word,
    label: stop.label,
    color: stop.color,
    x: (width * (2 * i + 1)) / 8,
  }))
  const track = { x1: stops[0]!.x, x2: stops[stops.length - 1]!.x, y: TRACK_Y }
  const knob = { index: chosen, x: stops[chosen]!.x, y: TRACK_Y, isDefault }
  return { width, height: SLIDER_HEIGHT, track, stops, knob }
}

/**
 * The level slider (0099): a track and the four stops in their colours
 * with their labels under them; the default's stop has "default" under
 * its label, and no ring of its own (0119: Nick's review). With `withKnob` (VS Code, which has no
 * region to drag in) it draws the knob on the level in force and the
 * track coloured up to it; without (the desktop), the knob's region draws
 * those over it, so they follow the pointer.
 */
export function sliderSvg(width: number, chosen: number, isDefault: boolean, withKnob = true): string {
  const place = sliderLayout(width, chosen, isDefault)
  const { track, knob } = place
  const lit = place.stops[knob.index]!
  let out = `<line x1="${n(track.x1)}" y1="${track.y}" x2="${n(track.x2)}" y2="${track.y}" stroke="#B4B2A9" stroke-width="2" stroke-linecap="round" opacity=".6"/>`
  if (withKnob && knob.x > track.x1) {
    out += `<line x1="${n(track.x1)}" y1="${track.y}" x2="${n(knob.x)}" y2="${track.y}" stroke="${lit.color}" stroke-width="3" stroke-linecap="round"/>`
  }
  place.stops.forEach((stop, i) => {
    if (i !== knob.index || !withKnob) {
      out += `<circle cx="${n(stop.x)}" cy="${track.y}" r="4" fill="#ffffff" stroke="${stop.color}" stroke-width="1.5"><title>${esc(stop.label)}</title></circle>`
    }
    const isLit = i === knob.index
    out += `<text x="${n(stop.x)}" y="32" font-size="11" text-anchor="middle" fill="${isLit ? stop.color : '#B4B2A9'}"${isLit ? ' font-weight="600"' : ''}>${esc(stop.label)}</text>`
  })
  if (withKnob) {
    if (!knob.isDefault) out += `<circle cx="${n(knob.x)}" cy="${knob.y}" r="10" fill="${lit.color}" opacity=".18"/>`
    out += `<circle cx="${n(knob.x)}" cy="${knob.y}" r="6" fill="${lit.color}"><title>${esc(knob.isDefault ? `${lit.label}, the default` : lit.label)}</title></circle>`
  }
  if (knob.isDefault) out += `<text x="${n(knob.x)}" y="44" font-size="9" text-anchor="middle" fill="#B4B2A9">default</text>`
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${n(width)} ${SLIDER_HEIGHT}" width="${n(width)}" height="${SLIDER_HEIGHT}"><style>text{font-family:system-ui,sans-serif}</style>${out}</svg>`
}

/**
 * What the desktop's knob region (`knob.tsx`) is handed (0099): the
 * slider's size, its track's height, each stop's centre and colour from
 * `sliderLayout`, the same layout the drawing reads, a cell's width, and
 * the level in force. Plain data, as a `Client`'s props must be.
 */
export type KnobProps = {
  width: number
  height: number
  trackY: number
  stops: number[]
  colors: string[]
  cellPx: number
  gap: number
  index: number
  isDefault: boolean
}

/** The knob region's props for a slider `width` CSS pixels wide, the knob on `chosen`. */
export function knobProps(width: number, chosen: number, isDefault: boolean): KnobProps {
  const place = sliderLayout(width, chosen, isDefault)
  return {
    width,
    height: SLIDER_HEIGHT,
    trackY: TRACK_Y,
    stops: place.stops.map(stop => stop.x),
    colors: place.stops.map(stop => stop.color),
    cellPx: CELL_PX,
    gap: RING_GAP,
    index: chosen,
    isDefault,
  }
}

/** The words "Up next" draws, for a reader that can't see it. */
export function upNextAlt(snapshot: Snapshot): string {
  if (snapshot.groups.length === 0) return 'Up next: no groups yet'
  return `Up next: ${snapshot.groups.map(chipWords).join('; ')}`
}
