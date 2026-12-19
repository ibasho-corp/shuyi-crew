// The level slider's knob on the desktop (0099): a region over the
// slider's drawing (`sliderSvg` without its knob), which draws the knob and
// the track's fill up to it, so both follow the pointer frame by frame:
// the pane doesn't redraw while the pointer is held, so nothing a hook
// draws could. Let go, and the knob snaps to the nearest stop and the
// region posts that stop to the hooks module (`{ type: 'drop', stop }`),
// which puts "Set the level to <stop>." in the chat. It reads nothing else
// and sends nothing anywhere.
//
// Its geometry is the props' (`knobProps`): each stop's centre from the
// layout the drawing reads, in CSS pixels, turned into cells at `cellPx`.
// A glyph's centre sits about `GLYPH_Y` pixels below its row's top, on a
// row `ROW` pixels tall (measured on the desktop, Nick's review).

import type { ClientModule } from 'claude-code'

import type { KnobProps } from './map'

/** A row's height in CSS pixels on the desktop. */
const ROW = 21

/** How far below its row's top a glyph's centre sits, in CSS pixels. */
const GLYPH_Y = 10.5

/** The fill's thickness, in CSS pixels, as the drawing's own. */
const FILL = 3

/** The knob glyph's half width, in cells. */
const KNOB_HALF = 0.95

/**
 * The knob: while held (`isHeld`) it follows the pointer (`at`, CSS pixels
 * along the slider); dropped, it stays on `dropped` until the level in
 * force changes from `seen`, the level in force when it was picked up.
 */
type State = { isHeld: boolean; at: number; dropped: number | null; seen: number }

/** Each instance's latest props, which its pointer listener, set once, reads. */
let latest: KnobProps | null = null

/** The stop nearest `x`. */
function nearest(stops: readonly number[], x: number): number {
  let best = 0
  stops.forEach((stop, i) => {
    if (Math.abs(stop - x) < Math.abs(stops[best]! - x)) best = i
  })
  return best
}

const Knob: ClientModule<KnobProps, State> = (props, surface) => {
  const { Box, Text } = surface.elements
  latest = props
  if (surface.state === undefined) {
    surface.onPointer(e => {
      const p = latest ?? props
      const now = surface.state
      const first = p.stops[0] ?? 0
      const last = p.stops[p.stops.length - 1] ?? p.width
      const at = Math.max(first, Math.min(last, (e.fine?.x ?? e.x + 0.5) * p.cellPx))
      if (e.type === 'down' && e.button === 'left') {
        surface.setState({ isHeld: true, at, dropped: null, seen: p.index })
      } else if (e.type === 'move' && now?.isHeld === true) {
        surface.setState({ ...now, at })
      } else if (e.type === 'up' && now?.isHeld === true) {
        const stop = nearest(p.stops, at)
        surface.setState({ isHeld: false, at: p.stops[stop]!, dropped: stop, seen: now.seen })
        surface.post({ type: 'drop', stop })
      }
    })
    surface.setState({ isHeld: false, at: props.stops[props.index] ?? 0, dropped: null, seen: props.index })
    return <Box width="100%" height="100%" />
  }
  const state = surface.state
  const shown = state.isHeld
    ? nearest(props.stops, state.at)
    : state.dropped !== null && props.index === state.seen
      ? state.dropped
      : props.index
  const x = state.isHeld ? state.at : (props.stops[shown] ?? 0)
  const color = props.colors[shown] ?? '#B4B2A9'
  // The fill runs from the first stop to the knob, in pieces that stop
  // short of each ring, so the rings stay on top of it.
  const pieces: { from: number; to: number }[] = []
  for (let i = 0; i + 1 < props.stops.length; i += 1) {
    const from = props.stops[i]! + props.gap
    const to = Math.min(props.stops[i + 1]! - props.gap, x)
    if (to > from) pieces.push({ from, to })
  }
  return (
    <Box width="100%" height="100%">
      {pieces.map((piece, i) => (
        <Box
          key={`fill-${i}`}
          position="absolute"
          left={piece.from / props.cellPx}
          top={(props.trackY - FILL / 2) / ROW}
          width={(piece.to - piece.from) / props.cellPx}
          height={FILL / ROW}
          backgroundColor={color}
        />
      ))}
      <Box key="knob" position="absolute" left={x / props.cellPx - KNOB_HALF} top={(props.trackY - GLYPH_Y) / ROW} width={2} height={1}>
        <Text color={color}>⬤</Text>
      </Box>
    </Box>
  )
}

export default Knob
