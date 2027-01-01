// The studio map and the pane's other drawings, as SVG text: pure
// functions of the snapshot, laid out as pane-v4.html shows. Today's goal
// glows at the hub, ringed by one segment per piece in its state's colour;
// a room per group with a desk sits around it, no bigger than its desks and
// its name need (0173, 0227); pixel workers sit at desks in each room, each
// state in its pose; a piece that needs the user with no session at work is
// an empty desk with its state's mark, and one that only waits is counted,
// not drawn; two workers that talk each have one small speech bubble at
// their own desk, and nothing is drawn between desks until the pointer is on
// one of them (0227, `talkHover`). The legend of every emote is drawn under
// it, as fixed-size items like the chips (`legendItems`).

import { COLOR, LEGEND, LEVELS, atWork, countStates, countedWords, groupName, isShown, runName, stateCount } from './model'
import type { Group, Run, RunState, Snapshot } from './model'
import { SPRITE_CSS, SYMBOLS } from './sprites'

/** The map's width, in its own units. */
export const WIDTH = 336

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

/** The "+n landed" line: its font size, its baseline under the name row, and the height it takes over the crates. */
const MORE = { size: 9, baseline: 8, h: 14 }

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
  { wall: '#4B1528', floor: '#72243E', edge: '#D4537E', text: '#FBEAF0', chip: '#FBEAF0', ink: '#4B1528', icon: 'shuyi-ic-heart' },
  { wall: '#042C53', floor: '#0C447C', edge: '#378ADD', text: '#E6F1FB', chip: '#E6F1FB', ink: '#042C53', icon: 'shuyi-ic-drop' },
]

/** The icons of the rooms past the sketch's four, drawn for 0227. */
const ICONS =
  '<symbol id="shuyi-ic-heart" viewBox="0 0 12 12" shape-rendering="crispEdges"><path fill="#2C2C2A" d="M1 1h3v1h-3zM8 1h3v1h-3zM0 2h1v1h-1zM4 2h1v1h-1zM7 2h1v1h-1zM11 2h1v1h-1zM0 3h1v1h-1zM5 3h2v1h-2zM11 3h1v1h-1zM0 4h1v1h-1zM11 4h1v1h-1zM0 5h1v1h-1zM11 5h1v1h-1zM0 6h1v1h-1zM11 6h1v1h-1zM1 7h1v1h-1zM10 7h1v1h-1zM2 8h1v1h-1zM9 8h1v1h-1zM3 9h1v1h-1zM8 9h1v1h-1zM4 10h1v1h-1zM7 10h1v1h-1zM5 11h2v1h-2z"/><path fill="#D4537E" d="M1 2h3v1h-3zM8 2h3v1h-3zM1 3h1v1h-1zM3 3h2v1h-2zM7 3h4v1h-4zM1 4h1v1h-1zM3 4h8v1h-8zM1 5h8v1h-8zM1 6h8v1h-8zM2 7h6v1h-6zM3 8h4v1h-4zM4 9h2v1h-2z"/><path fill="#F4C0D1" d="M2 3h1v1h-1zM2 4h1v1h-1z"/><path fill="#993556" d="M9 5h2v1h-2zM9 6h2v1h-2zM8 7h2v1h-2zM7 8h2v1h-2zM6 9h2v1h-2zM5 10h2v1h-2z"/></symbol>' +
  '<symbol id="shuyi-ic-drop" viewBox="0 0 12 12" shape-rendering="crispEdges"><path fill="#2C2C2A" d="M5 0h2v1h-2zM5 1h2v1h-2zM4 2h1v1h-1zM7 2h1v1h-1zM4 3h1v1h-1zM7 3h1v1h-1zM3 4h1v1h-1zM8 4h1v1h-1zM2 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM9 6h1v1h-1zM1 7h1v1h-1zM10 7h1v1h-1zM1 8h1v1h-1zM10 8h1v1h-1zM1 9h1v1h-1zM10 9h1v1h-1zM2 10h1v1h-1zM9 10h1v1h-1zM3 11h6v1h-6z"/><path fill="#378ADD" d="M5 2h2v1h-2zM5 3h2v1h-2zM4 4h4v1h-4zM3 5h1v1h-1zM5 5h4v1h-4zM3 6h1v1h-1zM5 6h4v1h-4zM2 7h1v1h-1zM4 7h4v1h-4zM2 8h1v1h-1zM4 8h4v1h-4zM2 9h5v1h-5zM3 10h2v1h-2z"/><path fill="#B5D4F4" d="M4 5h1v1h-1zM4 6h1v1h-1zM3 7h1v1h-1zM3 8h1v1h-1z"/><path fill="#185FA5" d="M8 7h2v1h-2zM8 8h2v1h-2zM7 9h3v1h-3zM5 10h4v1h-4z"/></symbol>'

/** The room style of the `index`th room; past the sixth they begin again. */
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
  '@keyframes tk{50%{transform:translateY(-.8px)}}.shuyi-talk{animation:tk 3s ease-in-out infinite}' +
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

/** A room: its group, the runs in it, and its place, which sets its style (`placesOf`). */
export type Room = { name: string; line: string | null; runs: Run[]; index: number }

/**
 * Each group's place, which sets its room's colour, icon and turn on the
 * map: when it was first named (0282), so a new order of the course moves
 * no room. "Other" comes after every named one; from a CLI before 0281 the
 * place is the group's turn in the snapshot.
 */
function placesOf(groups: readonly Group[]): number[] {
  const last = Math.max(-1, ...groups.map(g => g.named ?? -1))
  return groups.map((g, i) => g.named ?? (last < 0 ? i : last + 1))
}

/** Each group and its runs, by place; a run in no named group goes to "Other". */
function groupsOf(snapshot: Snapshot): Room[] {
  const places = placesOf(snapshot.groups)
  const list: Room[] = snapshot.groups
    .map((group: Group, i) => ({ name: groupName(group.name), line: group.line, runs: [], index: places[i]! }))
    .sort((a, b) => a.index - b.index)
  for (const run of snapshot.runs) {
    let room = list.find(r => r.name === groupName(run.group))
    if (room === undefined) {
      room = { name: groupName(run.group), line: null, runs: [], index: list.length === 0 ? 0 : list[list.length - 1]!.index + 1 }
      list.push(room)
    }
    room.runs.push(run)
  }
  return list
}

/**
 * The rooms the map draws: each group with a desk (0227: Nick saw empty
 * rooms, twice). What waits in the others is in the legend and "Up next",
 * what landed in the ring; with no desk anywhere the ring stands alone.
 * Each keeps its group's place, so its colour still matches its chip.
 */
export function rooms(snapshot: Snapshot): Room[] {
  return groupsOf(snapshot).filter(r => r.runs.some(atDesk))
}

/**
 * Whether a run has a desk (0173), so that every desk does something when
 * pressed: a live worker is on it, in any state, or it needs the user with
 * none on it (a question, a snag: an empty desk). Any other piece that
 * waits is counted, never drawn at a desk; a landed one is a crate, a
 * queued one waits in the ring.
 */
export function atDesk(run: Run): boolean {
  if (run.state === 'landed' || run.state === 'queued') return false
  return atWork(run) || run.state === 'needs-you' || run.state === 'snag'
}

/** The counts of `runs` in the legend's words and order, zeros left out. */
function countWords(runs: Run[]): string[] {
  const counts = countStates(runs)
  return LEGEND.filter(([state]) => counts[state] > 0).map(([state]) => stateCount(state, counts[state]))
}

/** A room's counts in words, for its hover. */
function roomWords(room: Room): string {
  const said = countWords(room.runs)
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
  const want: [number, RunState][] = [
    [counts.working, 'working'],
    [counts['needs-you'], 'needs-you'],
  ]
  const pills: Pill[] = []
  let right = 0
  for (const [count, state] of want.filter(([c]) => c > 0).reverse()) {
    const text = pillText(count)
    const w = 2 * PILL.pad + text.length * PILL.digit
    pills.unshift({ count, text, color: COLOR[state], words: stateCount(state, count), box: { x: right - w, y: PILL.top, w, h: PILL.h } })
    right -= w + PILL.gap
  }
  return pills
}

/** The units a room's badge takes off its name's width (0161): its pills and the gap before them, 0 for none. */
export function badgeWidth(r: Room): number {
  const pills = badgePills(r)
  return pills.length === 0 ? 0 : -pills[0].box.x + PILL.before
}

/** The most characters of another worker's name on a hover (0227): a title can be a whole sentence. */
const SHORT_NAME = 32

/** `name`, cut at a word with an ellipsis where it is over `most` characters. */
function shortName(name: string, most = SHORT_NAME): string {
  if (name.length <= most) return name
  const head = name.slice(0, most)
  const space = head.lastIndexOf(' ')
  return `${head.slice(0, space > 0 ? space : most).replace(/[\s,:;.]+$/, '')}…`
}

/** Whether a live worker sits at a desk on `run`. */
function isSeated(run: Run): boolean {
  return atDesk(run) && atWork(run)
}

/**
 * The runs the worker on `run` talks with (0227): the others of its threads
 * with a live worker at a desk, as `run` must have, so a bubble is never
 * alone on the map, and a line always has a desk at both ends.
 */
function partnersOf(snapshot: Snapshot, run: Run): Run[] {
  if (!isSeated(run)) return []
  return snapshot.runs
    .filter(other => other.item !== run.item && isSeated(other))
    .filter(other => snapshot.threads.some(t => t.unread > 0 && t.runs.includes(run.item) && t.runs.includes(other.item)))
}

/**
 * Whom the worker on `run` talks with, in plain words, or null for no one
 * (0227). It says no count and nothing of unread: what the agents have to
 * read is no notice to the user.
 */
export function talkOf(snapshot: Snapshot, run: Run): string | null {
  const names = partnersOf(snapshot, run).map(other => `“${shortName(runName(other))}”`)
  if (names.length === 0) return null
  const last = names.pop()!
  return `Talking with ${names.length === 0 ? last : `${names.join(', ')} and ${last}`}`
}

/**
 * One worker at its desk, as the map places it (ticket 0086): its run, its
 * place among the room's desks, its body, the emote over its head (none
 * while at work) and its hit area, the worker's whole slot, one worker
 * wide from under the room's name to the room's floor. The drawing and
 * the pane's buttons both read it, so a click lands on the worker drawn.
 * `desk` is a piece with no session at work (0089): its body is an empty
 * desk, never a person, its state's mark over it. `talk` is whom a
 * worker talks with and where its bubble is, null for no one (0227).
 */
export type PlacedWorker = { item: string; run: Run; slot: number; body: Box; emote: Box | null; talk: { words: string; box: Box } | null; hit: Box; desk: boolean }

/**
 * One room as the map places it: its box, where its floor starts, its
 * workers at desks and its landed crates, with how many landed pieces
 * have no crate drawn (`more`) and where that is said (its right end).
 * `need` is how tall the room itself must be; its box is its row's tallest.
 */
export type PlacedRoom = {
  room: Room
  box: Box
  need: number
  label: Label
  floor: number
  workers: PlacedWorker[]
  crates: { run: Run; box: Box }[]
  more: number
  moreAt: { x: number; y: number }
  badge: Pill[]
}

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
function crateWidth(ww: number, isEmptyDesk: boolean): number {
  const body = ((isEmptyDesk ? DESK.empty : DESK.person) * ww) / DESK.w
  return Math.min(CRATE.w, ww, (CRATE.share * body) / 1.25)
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
  const fit = Math.max(1, Math.min(desk.length, Math.floor(avail / least.w + 1e-9)))
  const rows = Math.ceil(desk.length / fit)
  const perRow = Math.ceil(desk.length / rows)
  let ww = Math.min(DESK.w, avail / perRow)
  if (r.runs.some(run => run.state === 'landed')) {
    const column = crateWidth(ww, desk.some(run => !atWork(run))) + 1
    if (avail - perRow * ww < column) {
      const strip = Math.min(column, avail - perRow * Math.min(ww, least.w))
      if (strip >= CRATE.min + 1) ww = (avail - strip) / perRow
    }
  }
  const s = ww / DESK.w
  return { count: desk.length, perRow, rows, ww, rowH: Math.max(least.h, (DESK.person + ROW.emote) * s + ROW.foot + 2) }
}

/**
 * The landed crates beside the desks of a room `w` wide (0153), `tall`
 * units from its name row to its foot: the strip the desks leave, a
 * crate's width, how many are drawn, and how many side by side. The
 * "+n landed" line takes its room over them only when it is drawn.
 */
function deskCrates(r: Room, w: number, desks: Desks, tall: number): { strip: number; crateW: number; count: number; across: number } {
  const landed = r.runs.filter(run => run.state === 'landed').length
  const strip = w - 2 * PAD - desks.perRow * desks.ww
  const isEmptyDesk = r.runs.some(run => atDesk(run) && !atWork(run))
  const crateW = Math.min(crateWidth(desks.ww, isEmptyDesk), strip - 1)
  if (landed === 0 || crateW < CRATE.min) return { strip, crateW, count: 0, across: 0 }
  const columns = Math.max(1, Math.floor(strip / (crateW + 1) + 1e-9))
  const fit = (room: number) => Math.min(landed, CRATE.most, columns * Math.max(1, Math.floor(room / (crateW * 1.25 + 1) + 1e-9)))
  const all = fit(tall - 4)
  const count = all === landed ? all : fit(tall - 4 - MORE.h)
  return { strip, crateW, count, across: Math.min(columns, count) }
}

/** The foot of a room's name row, down from the room's top, for a name of `lines` lines. */
function headHeight(lines: number): number {
  return 20 + NAME.line * (lines - 1)
}

/** The "+n landed" line's words, and about how wide they draw. */
function moreWords(count: number): string {
  return `+${count} landed`
}

function moreWidth(count: number): number {
  return (nameTextWidth(moreWords(count)) * MORE.size) / 11
}

/**
 * How tall a room `w` wide must be (0173): its name and its rows of
 * desks. A room whose desks wrap is always taller than one row of them at
 * full size, a least row for each row after the first (0153).
 */
function roomNeed(r: Room, w: number, least: Least): number {
  const head = headHeight(nameLines(r.name, nameWidth(w, badgeWidth(r))).length)
  const desks = setDesks(r, w, least)
  // A "+n landed" line wider than the crates' strip runs over the desks:
  // each row grows by what keeps their emotes under it.
  const { strip, count } = deskCrates(r, w, desks, desks.rows * desks.rowH)
  const more = r.runs.filter(run => run.state === 'landed').length - count
  const over = more > 0 && moreWidth(more) > strip ? MORE.baseline - 1 - (2 * desks.ww) / DESK.w : 0
  const wrapped = desks.rows === 1 ? 0 : DESK.person + ROW.emote + ROW.foot + 2 + (desks.rows - 1) * least.h
  return head + Math.max(desks.rows * (desks.rowH + over), wrapped) + 2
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
 * A talking worker's speech bubble (0227), in a worker's 68 units from its
 * body's top left: beside its head, the tail at the head, over its screen
 * and left of every emote, inside its slot. Its sprite's 9 by 8 pixels are
 * the worker's own size, 2 units each.
 */
const TALK = { x: 5, y: -9, w: 18, h: 16 }

/**
 * Places the worker in `slot` of a room at `box`: its desk in its row,
 * the rows sharing the room from under its name to its foot, each `rowH`
 * tall. Its hit area is its whole slot, so slots tile the room's rows.
 */
function placeWorker(run: Run, slot: number, box: Box, label: Label, desks: Desks, rowH: number, words: string | null): PlacedWorker {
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
  const talk = words === null ? null : { words, box: { x: x + TALK.x * s, y: body.y + TALK.y * s, w: TALK.w * s, h: TALK.h * s } }
  return { item: run.item, run, slot, body, emote, talk, hit, desk }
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

/** A talking worker's bubble at its own desk, with its words on hover (0227); '' for none. */
function talkMark({ talk }: PlacedWorker): string {
  if (talk === null) return ''
  const { x, y, w, h } = talk.box
  return `<g class="shuyi-talk"><title>${esc(talk.words)}</title><use href="#chibi-em-talk" x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}"/></g>`
}

/** Each state's screen colour at a desk: its own, but waiting's darker amber. */
function screen(state: RunState): string {
  return state === 'waiting' ? '#854F0B' : COLOR[state]
}

/**
 * A piece that needs the user with no session at work (0089, 0173): an
 * empty desk in its state's colour, never a person, with its state's mark over it.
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
 * is never wider nor taller than the smallest worker body in the room;
 * with little room the crates shrink, then stack, and those that still don't fit are counted
 * in `more`. No crate lies under a desk's hit area.
 */
function placeRoom(snapshot: Snapshot, r: Room, box: Box, least: Least): PlacedRoom {
  const { x, y, w, h } = box
  const lines = nameLines(r.name, nameWidth(w, badgeWidth(r)))
  const badge = badgePills(r).map(p => ({ ...p, box: { ...p.box, x: x + w - NAME.right + p.box.x, y: y + p.box.y } }))
  const label: Label = { lines, bottom: y + headHeight(lines.length) }
  const need = roomNeed(r, w, least)
  const moreAt = { x: x + w - 6, y: label.bottom + MORE.baseline }
  const desk = r.runs.filter(atDesk)
  const landed = r.runs.filter(run => run.state === 'landed')
  const crateBox = (fromRight: number, level: number, cw: number): Box => ({
    x: x + w - PAD - fromRight * (cw + 1),
    y: y + h - 6 - cw * 1.25 - level * (cw * 1.25 + 1),
    w: cw,
    h: cw * 1.25,
  })
  const desks = setDesks(r, w, least)
  const foot = y + h - 2
  const rowH = (foot - label.bottom) / desks.rows
  const workers = desk.map((run, slot) => placeWorker(run, slot, box, label, desks, rowH, talkOf(snapshot, run)))
  // The floor starts behind the first row's workers and runs to the room's foot.
  const floor = label.bottom + rowH - 32
  const { crateW, count, across } = deskCrates(r, w, desks, foot - label.bottom)
  const crates = landed.slice(0, count).map((run, i) => ({ run, box: crateBox(across - (i % across), Math.floor(i / across), crateW) }))
  return { room: r, box, need, label, floor, workers, crates, more: landed.length - crates.length, moreAt, badge }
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
    `<rect x="${n(x)}" y="${n(floorY)}" width="${n(w)}" height="${n(Math.min(10, floorH / 2))}" fill="${style.floor}"/>` +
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
  for (const placedWorker of placed.workers) out += worker(placedWorker) + talkMark(placedWorker)
  for (const crate of placed.crates) {
    const c = crate.box
    out += `<use href="#shuyi-landed" x="${n(c.x)}" y="${n(c.y)}" width="${n(c.w)}" height="${n(c.h)}"><title>${esc(runName(crate.run))}</title></use>`
  }
  if (placed.more > 0) {
    out += `<text x="${n(placed.moreAt.x)}" y="${n(placed.moreAt.y)}" font-size="${MORE.size}" fill="${style.text}" text-anchor="end">${moreWords(placed.more)}</text>`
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
  return Math.min(bandRoom(1), Math.max(ROOM_MIN, NAME.left + NAME.right + badgeWidth(r) + word + 1, 2 * PAD + desks * least.w))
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

/**
 * The most a room is wide (0173), what it needs: its desks at full size
 * with its crates beside them; its name on one line with its badge; never under `want`, what it asks.
 */
function roomMost(r: Room, want: number): number {
  const desks = r.runs.filter(atDesk).length
  const landed = r.runs.filter(run => run.state === 'landed').length
  const row = 2 * PAD + desks * DESK.w + Math.min(landed, CRATE.most) * (CRATE.w + 1)
  const title = NAME.left + NAME.right + badgeWidth(r) + nameTextWidth(r.name) + 1
  return Math.max(want, Math.min(bandRoom(1), Math.max(title, row)))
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
 * Shares `total` units by `weights`, each share held between its least and
 * its most (0173): what a room at its most leaves goes to the others, and
 * what none needs is left over.
 */
function shares(total: number, weights: number[], least: number[], most: number[]): number[] {
  const sum = (list: number[]) => list.reduce((a, b) => a + b, 0)
  if (sum(most) <= total) return most
  const at = (k: number) => weights.map((weight, i) => Math.min(most[i]!, Math.max(least[i]!, k * weight)))
  // The largest `k` whose shares fit, found by halving.
  let [lo, hi] = [0, total / Math.min(...weights)]
  for (let i = 0; i < 48; i++) {
    const mid = (lo + hi) / 2
    if (sum(at(mid)) <= total) lo = mid
    else hi = mid
  }
  return at(lo)
}

/**
 * One row of rooms, each as wide as the work it holds (its share of the
 * row by desk count), but none narrower than it asks nor wider than it
 * needs (0173): a row of small rooms leaves room over. Each is as tall as
 * the row's tallest needs (0119: one line more of name, one line taller;
 * 0153: one row more of desks, one row taller).
 */
function band(list: Room[], least: Least): Band {
  // A room is never so narrow that a worker's emote covers its name.
  const weights = list.map(r => Math.max(1.4, r.runs.filter(atDesk).length + 0.35 * r.runs.filter(run => run.state === 'landed').length))
  // A room asks for its name on two lines where the row has the room, then
  // on one, else only its longest word (0161): a badge never leaves a name
  // one word to a line beside empty space.
  const room = bandRoom(list.length)
  const wants = list.map(r => roomWant(r, least))
  for (const asked of [(r: Room) => roomWantLines(r, least, 2), (r: Room) => roomWantLines(r, least, 1)]) {
    list.forEach((r, i) => {
      const ask = asked(r)
      if (wants.reduce((sum, w) => sum + w, 0) - wants[i]! + ask <= room + 1e-9) wants[i] = Math.max(wants[i]!, ask)
    })
  }
  const widths = shares(room, weights, wants, list.map((r, i) => roomMost(r, wants[i]!)))
  const h = Math.max(...list.map((r, i) => roomNeed(r, widths[i]!, least)))
  return { rooms: list, widths, h }
}

/** The boxes of a row of rooms at `y`, inside the map's width with its inset, the row centred as the hub is (0173). */
function bandBoxes(b: Band, y: number): [Room, Box][] {
  let x = INSET + (bandRoom(b.rooms.length) - b.widths.reduce((sum, w) => sum + w, 0)) / 2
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
 * the rest below it, and the map's height. With no room the hub stands
 * alone, the same few units clear above and below (0227).
 */
function stack(list: Room[], least: Least) {
  const bands = intoBands(list, least).map(chunk => band(chunk, least))
  const above = Math.ceil(bands.length / 2)
  const boxes: [Room, Box][] = []
  let y = INSET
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

/** What the map says, for a reader that can't see it: every group's counts, those with no room too (0227). */
export function mapAlt(snapshot: Snapshot): string {
  const head = `Studio map: ${countStates(snapshot.runs).landed} of ${snapshot.runs.length} pieces landed`
  return [head, ...groupsOf(snapshot).filter(r => r.runs.length > 0).map(roomWords)].join('; ')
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
  return { width: WIDTH, height, hubY, rooms: boxes.map(([r, box]) => placeRoom(snapshot, r, box, least)) }
}

/** Each worker at a desk and its hit area, in the map's own units: what the pane lays a button over. */
export function hitMap(snapshot: Snapshot, mapWidth: number): { item: string; hit: Box }[] {
  return placeMap(snapshot, mapWidth).rooms.flatMap(r => r.workers.map(w => ({ item: w.item, hit: w.hit })))
}

/** About how many CSS pixels one of the pane's columns is on the desktop (a ruler in the pane: 83 columns, about 630 pixels). */
export const PX_PER_COLUMN = 7.5

/** How many CSS pixels one of the pane's rows is on the desktop (measured, `docs/research/0081-clickable-map.md`). */
export const PX_PER_ROW = 20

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

/**
 * The columns of a map `mapWidth` CSS pixels wide (0173), rounded down:
 * the pane's header ends there, as the map, the "Up next" bar and the
 * slider do, and leaves the scrollbar its room.
 */
export function columnsFor(mapWidth: number): number {
  return Math.max(1, Math.floor(mapWidth / PX_PER_COLUMN))
}

/** The narrowest a hover card is drawn, in columns, its border and padding included. */
export const HOVER_MIN = 12

/** A worker's words on its hover card (0086): its map title's, and its state's legend words. */
export function hoverWords(run: Run): string {
  return `${workerWords(run)} · ${stateWords(run.state)}`
}

/** A state in the legend's words. */
function stateWords(state: RunState): string {
  return LEGEND.find(([s]) => s === state)?.[1] ?? state
}

/**
 * One worker's button over the map (0086), placed by percentages of the
 * map so it holds at any width: a Box from the map's top-left to the far
 * corner of the worker's hit area (`span`), in whole percentages, the only
 * kind a Box takes, rounded down so the button never reaches past its
 * worker's slot; the card at that corner, in CSS pixels, back to the hit
 * area's near edges; and the hover card's side and its offset in columns
 * from the card, one clear column away, and its width in columns: the
 * words' or the room the map leaves on that side, whichever is less. A
 * talking worker has its lines and a small card instead (`talk`, 0227), as a
 * card beside it would cover the lines and whom they reach.
 */
export type HitButton = {
  item: string
  run: Run
  span: { width: string; height: string }
  card: { width: number; height: number }
  hover: { side: 'left' | 'right'; offset: number; width: number; words: string } | null
  talk: TalkHover | null
}

/** A share of the map in whole percent, rounded down (a Box takes `/^\d{1,3}%$/`). */
function percent(part: number, whole: number): number {
  return Math.max(0, Math.min(100, Math.floor((100 * part) / whole + 1e-9)))
}

/**
 * The buttons over a map drawn `mapWidth` by `mapHeight` CSS pixels, one
 * per run at a desk, a worker's or an empty one (0186, 0173: every desk does
 * something when pressed), in the order they are painted: farthest from
 * the map's top-left first (the lower row of rooms, then the room at the
 * right, then in a room its lower row of desks, then the desk at the
 * right), so no Box, which takes the pointer over all it spans, covers a
 * button painted before it.
 */
export function hitButtons(snapshot: Snapshot, mapWidth: number, mapHeight: number): HitButton[] {
  const place = placeMap(snapshot, mapWidth)
  const [kx, ky] = [mapWidth / place.width, mapHeight / place.height]
  const columns = mapWidth / PX_PER_COLUMN
  return place.rooms
    .flatMap(r => r.workers.map(w => ({ ...w, box: r.box })))
    .sort((a, b) => b.box.y - a.box.y || b.box.x - a.box.x || b.hit.y - a.hit.y || b.hit.x - a.hit.x)
    .map(({ item, run, hit, talk }) => {
      const [across, down] = [percent(hit.x + hit.w, place.width), percent(hit.y + hit.h, place.height)]
      const card = {
        width: Math.max(1, Math.floor((across * mapWidth) / 100 - hit.x * kx)),
        height: Math.max(1, Math.floor((down * mapHeight) / 100 - hit.y * ky)),
      }
      if (talk !== null) {
        const corner = { x: (across * mapWidth) / 100 - card.width, y: (down * mapHeight) / 100 - card.height }
        const worker = place.rooms.flatMap(r => r.workers).find(w => w.item === item)!
        return { item, run, span: { width: `${across}%`, height: `${down}%` }, card, hover: null, talk: talkHover(snapshot, place, worker, mapWidth, corner) }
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
        talk: null,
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

/** A point on the map, in its own units. */
export type Point = { x: number; y: number }

/** The lines' colour (0227). */
export const TALK_LINE = '#AFA9EC'

/** How far over a desk's slot's foot its lines run (0227): under the desks, over nothing. */
const LANE = 2.5

/** How far in from a room's left edge a line runs up or down it: beside its icon, its name and its desks. */
const SIDE = 2

/** The room a line keeps from the hub's ring. */
const HUB_CLEAR = 5

/**
 * The way from the desk `a` to the desk `b`, as corners of a line that runs
 * like a cable on the floor (0227): out under the desk, along the foot of
 * its row, up or down a room at its left edge, between the rooms and round
 * the ring. So it never crosses a title, a worker, a mark or a crate.
 */
function wayBetween(place: MapPlace, a: PlacedWorker, b: PlacedWorker): Point[] {
  const roomOf = (w: PlacedWorker) => place.rooms.find(r => r.workers.includes(w))!
  const [ra, rb] = [roomOf(a), roomOf(b)]
  const middle = (w: PlacedWorker) => w.hit.x + w.hit.w / 2
  const foot = (w: PlacedWorker) => w.body.y + w.body.h
  const lane = (w: PlacedWorker) => w.hit.y + w.hit.h - LANE
  const side = (r: PlacedRoom) => r.box.x + SIDE
  const way: Point[] = [{ x: middle(a), y: foot(a) }, { x: middle(a), y: lane(a) }]
  const end: Point[] = [{ x: middle(b), y: lane(b) }, { x: middle(b), y: foot(b) }]
  if (ra === rb) {
    if (a.hit.y !== b.hit.y) way.push({ x: side(ra), y: lane(a) }, { x: side(ra), y: lane(b) })
    return [...way, ...end]
  }
  const tops = [...new Set(place.rooms.map(r => r.box.y))].sort((p, q) => p - q)
  const rows = tops.map(top => place.rooms.filter(r => r.box.y === top))
  const [ia, ib] = [tops.indexOf(ra.box.y), tops.indexOf(rb.box.y)]
  const bottomOf = (i: number) => rows[i]![0]!.box.y + rows[i]![0]!.box.h
  // The corridor under row `i`, as heights near it and near the next row:
  // one line's, but round the ring's two sides.
  const isHub = (i: number) => bottomOf(i) < place.hubY && tops[i + 1]! > place.hubY
  const under = (i: number) => (isHub(i) ? bottomOf(i) + HUB_GAP / 2 : (bottomOf(i) + tops[i + 1]!) / 2)
  const over = (i: number) => (isHub(i - 1) ? tops[i]! - HUB_GAP / 2 : under(i - 1))
  // Leaving or entering a room at `y`: straight under a desk of its last
  // row where `y` is below the room, else along its left edge.
  const isStraight = (r: PlacedRoom, w: PlacedWorker, y: number) => y > r.box.y && r.workers.every(o => o.hit.y <= w.hit.y)
  const door = (r: PlacedRoom, w: PlacedWorker, y: number) => (isStraight(r, w, y) ? middle(w) : side(r))
  const isDown = ib > ia || (ib === ia && ia < rows.length - 1)
  let at = { x: 0, y: isDown ? under(ia) : over(ia) }
  at.x = door(ra, a, at.y)
  if (at.x !== middle(a)) way.push({ x: at.x, y: lane(a) })
  way.push(at)
  const go = (x: number, y: number) => {
    way.push({ x, y: at.y }, { x, y })
    at = { x, y }
  }
  // Across the ring's gap: at the wanted side, but clear of the ring.
  const round = (x: number) => {
    const clear = HUB_R + HUB_CLEAR
    return Math.abs(x - WIDTH / 2) >= clear ? x : WIDTH / 2 + (x + at.x < WIDTH ? -clear : clear)
  }
  const last = ib > ia ? over(ib) : ib < ia ? under(ib) : at.y
  const enter = door(rb, b, last)
  const step = ib > ia ? 1 : -1
  for (let i = ia; i !== ib; i += step) {
    // The gap between row `i` and the next, then that row, if it isn't `b`'s, by a room's left edge.
    const far = step === 1 ? over(i + 1) : under(i - 1)
    const through = i + step === ib ? enter : rows[i + step]!.map(side).reduce((p, q) => (Math.abs(q - at.x) < Math.abs(p - at.x) ? q : p))
    if (Math.abs(far - at.y) > 1e-9) go(round(through), far)
    if (i + step !== ib) go(through, step === 1 ? under(i + 1) : over(i - 1))
  }
  way.push({ x: enter, y: at.y })
  if (enter !== middle(b)) way.push({ x: enter, y: lane(b) })
  return [...way, ...end]
}

/** `way` without corners that turn nothing. */
function corners(way: Point[]): Point[] {
  const kept: Point[] = []
  for (const p of way) {
    const [q, r] = [kept.at(-1), kept.at(-2)]
    if (q !== undefined && Math.abs(q.x - p.x) < 1e-6 && Math.abs(q.y - p.y) < 1e-6) continue
    const isOn = (k: 'x' | 'y') => q !== undefined && r !== undefined && Math.abs(q[k] - p[k]) < 1e-6 && Math.abs(r[k] - q[k]) < 1e-6
    if (isOn('x') || isOn('y')) kept.pop()
    kept.push(p)
  }
  return kept
}

/** The lines of the worker on `item` (0227): one to each worker it talks with, from its desk to theirs. */
export function talkWays(snapshot: Snapshot, place: MapPlace, item: string): { to: string; way: Point[] }[] {
  const seats = new Map(place.rooms.flatMap(r => r.workers).map(w => [w.item, w]))
  const from = seats.get(item)
  if (from === undefined) return []
  const ways = partnersOf(snapshot, from.run).map(other => ({ to: other.item, way: corners(wayBetween(place, from, seats.get(other.item)!)) }))
  // A line straight down out of the room takes the ones along the same row
  // of desks with it, so two never run side by side there.
  const room = place.rooms.find(r => r.workers.includes(from))!
  const under = ways.map(({ way }) => way[1]!).find(p => p.y > room.box.y + room.box.h && Math.abs(p.x - ways[0]!.way[0]!.x) < 1e-6)?.y
  return ways.map(({ to, way }) => {
    const other = seats.get(to)!
    if (under === undefined || !room.workers.includes(other) || other.hit.y !== from.hit.y) return { to, way }
    const [a, b] = [way[0]!, way.at(-1)!]
    return { to, way: [a, { x: a.x, y: under }, { x: b.x, y: under }, b] }
  })
}

/**
 * A still drawing laid over the map: its corner from a Box's top left in
 * cells, its size in CSS pixels, and its Box's width in columns. The app
 * draws a picture no wider than its Box, and gives an absolute Box with no
 * width only what its parent has right of `left`: without `columns` a line
 * shrinks to its worker's own desk, and one past it is gone (0227).
 */
export type Piece = { left: number; top: number; columns: number; width: number; height: number; source: string }

/** What the pane shows while the pointer is on a talking worker (0227): its lines, and a card with its name, `under` pixels below the map where no place on it is free. */
export type TalkHover = { lines: Piece[]; label: Piece & { words: string; under: number } }

/** A talking worker's card (0227): text as big as the pane's, in CSS pixels. */
const CARD = { font: 12, line: 17, padX: 9, padY: 6, gap: 6, widths: [200, 160, 130], far: 170 }

/** One box of words, each line in its colour. */
function cardOf(lines: { text: string; color: string }[], edge: string): { source: string; width: number; height: number } {
  const long = (text: string) => Math.ceil(cardText(text))
  const width = Math.max(...lines.map(l => long(l.text))) + 2 * CARD.padX
  const height = lines.length * CARD.line + 2 * CARD.padY
  const texts = lines.map((l, i) => `<text x="${CARD.padX}" y="${CARD.padY + i * CARD.line + 13}" fill="${l.color}" textLength="${long(l.text)}" lengthAdjust="spacing">${esc(l.text)}</text>`)
  const source =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}">` +
    `<rect x=".5" y=".5" width="${width - 1}" height="${height - 1}" rx="6" fill="#2C2C2A" stroke="${edge}"/>` +
    `<g font-size="${CARD.font}" font-family="system-ui,sans-serif">${texts.join('')}</g></svg>`
  return { source, width, height }
}

/** About how wide `text` draws on a card. */
function cardText(text: string): number {
  return ([...text].reduce((sum, c) => sum + charWidth(c), 0) * CARD.font) / 11
}

/**
 * Where on the map a card `w` by `h` CSS pixels is over nothing that is
 * drawn, nearest to `me`, or null where that is nowhere near: beside the
 * ring, or on a wall with no desk. It touches no `block` and no room's edge.
 */
function freePlace(place: MapPlace, k: number, me: Box, blocks: Box[], w: number, h: number): Point | null {
  const [right, down] = [place.width * k - w, place.height * k - h]
  const rooms = place.rooms.map(r => grown(r.box, k, 0))
  const isFree = (x: number, y: number) => {
    const near = Math.hypot(Math.max(x - (WIDTH / 2) * k, 0, (WIDTH / 2) * k - x - w), Math.max(y - place.hubY * k, 0, place.hubY * k - y - h))
    if (near < HUB_R * k + CARD.gap) return false
    const touches = (b: Box, g: number) => x < b.x + b.w + g && b.x < x + w + g && y < b.y + b.h + g && b.y < y + h + g
    if (blocks.some(b => touches(b, 0))) return false
    return rooms.every(b => !touches(b, 4) || (x >= b.x + 4 && x + w <= b.x + b.w - 4 && y >= b.y + 4 && y + h <= b.y + b.h - 4))
  }
  // Only the places near enough, and only those nearer than the best so far are looked at.
  const step = 6
  const first = (edge: number) => Math.max(0, Math.ceil(edge / step) * step)
  let best: { far: number; at: Point } | null = null
  for (let y = first(me.y - h - CARD.far); y <= Math.min(down, me.y + me.h + CARD.far); y += step) {
    const above = Math.max(y - me.y - me.h, 0, me.y - y - h)
    if (above >= (best?.far ?? Infinity)) continue
    for (let x = first(me.x - w - CARD.far); x <= Math.min(right, me.x + me.w + CARD.far); x += step) {
      const gap = Math.hypot(Math.max(x - me.x - me.w, 0, me.x - x - w), above)
      const far = gap + Math.abs(x + w / 2 - me.x - me.w / 2) / 4
      if (gap <= CARD.far && far < (best?.far ?? Infinity) && isFree(x, y)) best = { far, at: { x, y } }
    }
  }
  return best?.at ?? null
}

/** A box of the map in CSS pixels, `by` wider on each side. */
function grown(b: Box, k: number, by: number): Box {
  return { x: b.x * k - by, y: b.y * k - by, w: b.w * k + 2 * by, h: b.h * k + 2 * by }
}

/**
 * A talking worker's lines and card (0227), placed from its button's top
 * left (`from`, in CSS pixels). A line is thin bars, one for each stretch,
 * from the underside of one desk's top to the other's: a Box takes the
 * pointer over all it spans, so a drawing the size of the map would hold the
 * hover on. Nothing is drawn round a bubble, whoever is hovered (Nick's review).
 */
function talkHover(snapshot: Snapshot, place: MapPlace, worker: PlacedWorker, mapWidth: number, from: Point): TalkHover {
  const k = mapWidth / place.width
  const thick = Math.max(2, Math.round(1.2 * k))
  const pieceAt = (x: number, y: number, size: { width: number; height: number; source: string }): Piece => ({
    left: (x - from.x) / CELL_PX,
    top: (y - from.y) / PX_PER_ROW,
    columns: Math.ceil(size.width / CELL_PX),
    ...size,
  })
  // Both ends of a bar round as every other bar's do, so two bars that meet at a corner end flush.
  const edge = (at: number) => Math.round(at * k - thick / 2)
  const bar = (p: Point, q: Point): Box => {
    const [x, y] = [edge(Math.min(p.x, q.x)), edge(Math.min(p.y, q.y))]
    return { x, y, w: edge(Math.max(p.x, q.x)) + thick - x, h: edge(Math.max(p.y, q.y)) + thick - y }
  }
  const workers = place.rooms.flatMap(r => r.workers)
  const seats = new Map(workers.map(w => [w.item, w]))
  // A desk's legs are 5 of its 34 pixels' width tall: a line ends under its top.
  const upTo = (w: PlacedWorker, p: Point) => ({ x: p.x, y: p.y - (5 * w.body.w) / 34 })
  const bars = talkWays(snapshot, place, worker.item).flatMap(({ to, way }) => {
    const other = seats.get(to)!
    const line = [upTo(worker, way[0]!), ...way.slice(1, -1), upTo(other, way.at(-1)!)]
    return line.slice(1).map((q, i) => bar(line[i]!, q))
  })
  // Two lines that share a stretch draw it once.
  const once = [...new Map(bars.map(b => [`${b.x} ${b.y} ${b.w} ${b.h}`, b])).values()]
  const lines = once.map(b =>
    pieceAt(b.x, b.y, { width: b.w, height: b.h, source: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${b.w} ${b.h}" width="${b.w}" height="${b.h}"><rect width="${b.w}" height="${b.h}" fill="${TALK_LINE}"/></svg>` }),
  )
  const blocks = [
    ...once.map(b => grown(b, 1, CARD.gap)),
    ...workers.map(w => grown(w.hit, k, 2)),
    ...place.rooms.flatMap(r => [
      { x: r.box.x * k, y: r.box.y * k, w: r.box.w * k, h: (r.label.bottom - r.box.y) * k },
      ...r.crates.map(c => grown(c.box, k, 4)),
      ...(r.more > 0 ? [grown({ x: r.moreAt.x - moreWidth(r.more), y: r.moreAt.y - MORE.h, w: moreWidth(r.more), h: MORE.h + 4 }, k, 4)] : []),
    ]),
  ]
  const color = COLOR[worker.run.state]
  const me = grown(worker.hit, k, 0)
  const cards = CARD.widths.map(most => {
    let name = SHORT_NAME
    while (name > 8 && cardText(shortName(runName(worker.run), name)) + 2 * CARD.padX > Math.min(most, mapWidth)) name--
    const texts = [
      { text: shortName(runName(worker.run), name), color: '#F1EFE8' },
      { text: stateWords(worker.run.state), color },
    ]
    return { ...cardOf(texts, color), words: texts.map(t => t.text).join(' · ') }
  })
  for (const card of cards) {
    const at = freePlace(place, k, me, blocks, card.width, card.height)
    if (at !== null) return { lines, label: { ...pieceAt(at.x, at.y, card), words: card.words, under: 0 } }
  }
  // No free place near it: under the map, in the room the pane keeps there.
  const card = cards[0]!
  const x = Math.max(0, Math.min(mapWidth - card.width, me.x + me.w / 2 - card.width / 2))
  return { lines, label: { ...pieceAt(Math.round(x), Math.round(place.height * k) + 4, card), words: card.words, under: card.height + 4 } }
}

/** The room to keep under the map for the cards no place on it is free for (0227), in CSS pixels. */
export function hoverStrip(buttons: HitButton[]): number {
  return Math.max(0, ...buttons.map(b => b.talk?.label.under ?? 0))
}

/** A clear drawing `height` CSS pixels tall: room that is kept. */
export function gapSvg(height: number): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 ${height}" width="1" height="${height}"></svg>`
}

/** The near-invisible card a worker's button holds (0081): one still rect at 0.01 opacity, which takes the press over its whole box. */
export function cardSvg(width: number, height: number): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}"><rect width="${width}" height="${height}" fill="#FFFFFF" fill-opacity="0.01"/></svg>`
}

/**
 * The ring round the desk of the piece `marked` (0208), whose press opened
 * nothing: light over dark, so it shows on every room's colours and over
 * whatever else is drawn there; '' where no desk is its.
 */
function ring(placed: PlacedRoom[], marked: string | null): string {
  const hit = placed.flatMap(r => r.workers).find(w => w.item === marked)?.hit
  if (hit === undefined) return ''
  const at = `x="${n(hit.x + 2)}" y="${n(hit.y + 2)}" width="${n(Math.max(1, hit.w - 4))}" height="${n(Math.max(1, hit.h - 4))}" rx="6" fill="none"`
  return `<g class="shuyi-marked"><rect ${at} stroke="#2C2C2A" stroke-width="5"/><rect ${at} stroke="#FFFFFF" stroke-width="2.5"/></g>`
}

/**
 * The studio map, as one SVG document, laid out for the width it is drawn
 * at in CSS pixels, with a ring round the desk of the piece `marked`.
 */
export function mapSvg(snapshot: Snapshot, mapWidth: number, marked: string | null = null): string {
  const place = placeMap(snapshot, mapWidth)
  const { height, hubY, rooms: placed } = place
  const cx = WIDTH / 2
  return (
    // Its own size, which the pane scales to the `width` the mod gives it,
    // the height following (the size probes, 2026-12-17).
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${n(height)}" width="${WIDTH}" height="${n(height)}">` +
    `<style>${SPRITE_CSS}${MAP_CSS}</style><defs>${SYMBOLS}${ICONS}${LANDED}</defs>` +
    placed.map(room).join('') +
    hub(snapshot, cx, hubY) +
    ring(placed, marked) +
    '</svg>'
  )
}

/** What a chip says of a mark (0282): not "next", which counts what is to come. */
const FIRST = ' · first'

/** The widest a marked ticket's title is drawn on its chip, in CSS pixels (0282): with it the chip fits the narrowest map, `MAP_MIN`. */
const CHIP_TITLE = 150

/** A marked ticket's title, cut to fit its chip. */
function chipTitle(title: string): string {
  let most = title.length
  while (most > 1 && chipTextWidth(shortName(title, most)) > CHIP_TITLE) most--
  return shortName(title, most)
}

/** How many of a group's pieces come next. */
function toCome(group: Group): number {
  return group.ready + group.waiting
}

/** A group's chip's words: the group, how many of its pieces come next, whether it is marked next, and the conductor's line. */
function groupWords(group: Group, isFirst: boolean): string {
  const line = group.line === null ? '' : ` · ${group.line}`
  return `${groupName(group.name)} · ${toCome(group)} next${isFirst ? FIRST : ''}${line}`
}

/**
 * One entry of "Up next" (0282): a group, or a ticket marked next. `words`
 * is what its chip draws, `said` the same with a title whole, for the
 * hover and a reader that can't see it; `index` its room's place, and
 * `share` the pieces its segment of the bar stands for.
 */
export type Next = { words: string; said: string; index: number; share: number; hasChip: boolean }

/**
 * "Up next" in the order workers are given (0282): what is marked next,
 * in the snapshot's order, then the other groups in the course's. A marked
 * ticket's piece is its own segment of the bar, taken off its group's, so
 * the bar still stands for each piece once; the group's chip counts it.
 */
export function upNext(snapshot: Snapshot): Next[] {
  const places = placesOf(snapshot.groups)
  const indexOf = (name: string | null) => snapshot.groups.findIndex(g => g.name === name)
  const marked: ({ run: Run; at: number } | { at: number })[] = []
  for (const mark of snapshot.next ?? []) {
    if ('group' in mark) {
      const at = indexOf(mark.group)
      if (at >= 0 && toCome(snapshot.groups[at]!) > 0) marked.push({ at })
      continue
    }
    const run = snapshot.runs.find(r => r.item === mark.item)
    const at = run === undefined ? -1 : indexOf(run.group)
    if (run !== undefined && at >= 0) marked.push({ run, at })
  }
  const ofGroup = (at: number, isFirst: boolean): Next => {
    const group = snapshot.groups[at]!
    const words = groupWords(group, isFirst)
    const apart = marked.filter(m => 'run' in m && m.at === at).length
    return { words, said: words, index: places[at]!, share: Math.max(0, toCome(group) - apart), hasChip: toCome(group) > 0 }
  }
  const isMarked = (at: number) => marked.some(m => !('run' in m) && m.at === at)
  return [
    ...marked.map(m => {
      if (!('run' in m)) return ofGroup(m.at, true)
      const title = runName(m.run)
      return { words: `${chipTitle(title)}${FIRST}`, said: `${title}${FIRST}`, index: places[m.at]!, share: 1, hasChip: true }
    }),
    ...snapshot.groups.flatMap((_, at) => (isMarked(at) ? [] : [ofGroup(at, false)])),
  ]
}

/** The chips of "Up next": a marked ticket's, and one for each group with work to come. */
export function chips(snapshot: Snapshot): Next[] {
  return upNext(snapshot).filter(next => next.hasChip)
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
 * The "Up next" bar: one segment per group with work to come and per
 * ticket marked next, in the chips' order, as wide as its share. Laid out in percentages at a fixed height, so it takes the
 * width the pane gives it, the map's (0173), while it stays as thick.
 */
export function nextBarSvg(snapshot: Snapshot): string {
  const next = upNext(snapshot).filter(({ share }) => share > 0)
  const total = next.reduce((sum, { share }) => sum + share, 0)
  let bar = '<rect x="0" y="0" width="100%" height="8" rx="4" fill="#D3D1C7" opacity=".4"/>'
  if (total > 0) {
    let at = 0
    for (const { said, index, share } of next) {
      const wide = (100 * share) / total
      bar += `<svg x="${n(at)}%" y="0" width="${n(wide)}%" height="8"><rect x="0" y="0" width="100%" height="8" rx="4" fill="${roomStyle(index).edge}"><title>${esc(said)}</title></rect></svg>`
      at += wide
    }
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

/** About how wide `text` draws on a chip, in CSS pixels. */
function chipTextWidth(text: string): number {
  return Math.round([...text].reduce((sum, c) => sum + charWidth(c), 0))
}

/** A chip's height, in CSS pixels. */
export const CHIP_HEIGHT = 18

/**
 * One chip: its room's icon and its `words` on a rounded pill as
 * tall as its text. The words are set to the width the pill gives them
 * (`textLength`), so the pill ends where they do; the pane wraps the
 * chips by its width.
 */
export function chipSvg({ words, index }: Pick<Next, 'words' | 'index'>): { source: string; width: number } {
  const style = roomStyle(index)
  const textWidth = chipTextWidth(words)
  const width = 21 + textWidth + 7
  const symbol = `${SYMBOLS}${ICONS}`.match(new RegExp(`<symbol id="${style.icon}"[^]*?</symbol>`))?.[0] ?? ''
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
 * speech bubble, each a fixed-size item (Nick's review: the legend keeps
 * its size as the map grows), which the pane wraps by its width. A change
 * to sign off has its own line over the map (0166), so its emote is named
 * here and only the other pieces are counted.
 */
export function legendItems(snapshot: Snapshot): { source: string; width: number; alt: string }[] {
  const counts = countStates(snapshot.runs)
  const symbol = (id: string) =>
    id === 'shuyi-landed'
      ? `${SYMBOLS.match(/<symbol id="chibi-crate"[^]*?<\/symbol>/)?.[0] ?? ''}${LANDED}`
      : (SYMBOLS.match(new RegExp(`<symbol id="${id}"[^]*?</symbol>`))?.[0] ?? '')
  // Only the states some piece is in (0156), and the speech
  // bubble only while the map draws one (0227).
  const listed = countStates(snapshot.runs.filter(run => !isShown(run)))
  const items = LEGEND.filter(([state]) => counts[state] > 0).map(([state]) => {
    const words = countedWords(state, listed[state] || 1)
    const emote = EMOTES[state]
    const mark =
      emote === undefined
        ? `<rect x="2" y="5" width="8" height="8" rx="2" fill="${COLOR[state]}"/>`
        : `<use href="#${emote[0]}" x="0" y="${n((CHIP_HEIGHT - emote[2] * 1.4) / 2)}" width="${n(emote[1] * 1.4)}" height="${n(emote[2] * 1.4)}"/>`
    const markWidth = emote === undefined ? 10 : Math.ceil(emote[1] * 1.4)
    return legendItem(mark, markWidth, listed[state] === 0 ? '' : String(listed[state]), COLOR[state], words, emote === undefined ? '' : symbol(emote[0]))
  })
  if (snapshot.runs.some(run => talkOf(snapshot, run) !== null)) {
    const bubble = `<use href="#chibi-em-talk" x="0" y="3" width="14" height="12.44"/>`
    items.push(legendItem(bubble, 14, '', '', 'talking to each other', symbol('chibi-em-talk')))
  }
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
  return `Up next: ${upNext(snapshot).map(next => next.said).join('; ')}`
}
