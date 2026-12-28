// Plays the pictures, one after the other. It never covers what you read: when there's text behind it, only its face
// looks out beside the prompt.

import type { ClientModule, ClientSurface } from 'claude-code'

import type { Piece, Shown } from '../types'

type Me = {
  who: Shown
  /** Which picture. */
  at: number
  stop: () => void
  isDucked: boolean
  /** For how long nothing was behind it. */
  calm: number
}

/** It only gets up again when nothing was behind it for a moment. Otherwise, it would jump while text comes in. */
const CALM = 1500
/** Its face, when it can't be seen whole. */
const FACE = 3
const SIGNS: Record<string, string> = { working: '...', 'needs-you': '!', stuck: '?', sleeping: 'zZ' }

const Plays: ClientModule<Shown, { me: Me }> = (who, surface) => {
  const { Box, Text } = surface.elements
  const me = surface.state?.me ?? { who, at: 0, stop: () => {}, isDucked: false, calm: CALM }

  if (surface.state === undefined || JSON.stringify(me.who) !== JSON.stringify(who)) {
    me.who = who
    me.at = 0
    play(me, surface)
  }

  if (surface.state === undefined) {
    surface.setState({ me })
  }
  const isNarrow = surface.columns > 0 && surface.columns < who.wide
  const top = behind(surface, who)

  if (isNarrow || top.isInTheWay) {
    me.isDucked = true
    me.calm = 0
  } else if (me.calm >= CALM) {
    me.isDucked = false
  }
  const picture = who.pictures[surface.isMotionReduced ? 0 : me.at] ?? who.pictures[0]
  const all = surface.columns || who.wide
  const wide = Math.min(all, who.wide)
  const high = me.isDucked ? Math.min(FACE, who.high - top.rows) : who.high
  const from = me.isDucked ? within(who.eyes.row - Math.floor(high / 2), who.high - high) : 0
  const left = within(who.eyes.column - Math.floor(wide / 2), who.wide - wide)
  const sign = me.isDucked ? (SIGNS[who.does] ?? '') : ''

  return (
    <Box flexDirection="column" justifyContent="flex-end" alignItems="center" width={all} height={who.high + 1}>
      {high > 0 &&
        picture?.rows.slice(from, from + high).map(row => (
          <Box>
            {cut(row, left, wide).map(piece => (
              <Text wrap="clip" color={piece.color}>
                {piece.text}
              </Text>
            ))}
          </Box>
        ))}
      {top.rows <= who.high && (
        <Box justifyContent="center" gap={1}>
          <Text dimColor={who.says === ''} wrap="truncate">
            {who.says || who.name}
          </Text>
          {sign !== '' && <Text>{sign}</Text>}
        </Box>
      )}
    </Box>
  )
}

export default Plays

function play(me: Me, surface: ClientSurface<{ me: Me }>) {
  me.stop()
  const { ms } = me.who.pictures[me.at] ?? { ms: 1000 }
  me.stop = surface.every(ms, () => {
    me.calm += ms
    const next = (me.at + 1) % me.who.pictures.length

    if (next !== me.at || me.isDucked) {
      me.at = next
      surface.setState({ me })
    }
    play(me, surface)
  })
}

/** How many of our rows, from the top, have something behind them, and whether we'd cover it. */
function behind(surface: ClientSurface<{ me: Me }>, who: Shown) {
  const inside = surface.beneath.filter(b => b.x < surface.columns && b.x + b.columns > 0 && b.y + b.rows > 0)
  /** A long name makes it wider, and then it stands in the middle. */
  const beside = Math.max(0, Math.floor((surface.columns - who.wide) / 2))
  const covers = (row: number) => {
    const [start, end] = extent(who, row).map(x => x + beside) as [number, number]

    return inside.some(b => b.y <= row && row < b.y + b.rows && b.x < end + 1 && b.x + b.columns > start - 1)
  }

  return {
    rows: Math.max(0, ...inside.map(b => b.y + b.rows)),
    isInTheWay: Array.from({ length: who.high }, (_, row) => row).some(covers),
  }
}

/** From where to where something is drawn in this row, in any of the pictures. */
function extent(who: Shown, row: number): [number, number] {
  const lines = who.pictures.map(picture => (picture.rows[row] ?? []).map(piece => piece.text).join(''))
  const drawn = lines.filter(line => line.trim() !== '')

  return [
    Math.min(Infinity, ...drawn.map(line => line.search(/\S/))),
    Math.max(-Infinity, ...drawn.map(line => line.trimEnd().length)),
  ]
}

function within(value: number, most: number): number {
  return Math.max(0, Math.min(value, most))
}

function cut(row: Piece[], left: number, wide: number): Piece[] {
  let x = 0

  return row.flatMap(piece => {
    const text = piece.text.slice(Math.max(0, left - x), Math.max(0, left + wide - x))
    x += piece.text.length

    return text === '' ? [] : [{ ...piece, text }]
  })
}
