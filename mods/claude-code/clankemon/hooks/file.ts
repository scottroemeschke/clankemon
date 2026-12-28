// The file that `clankemon` writes. What's in it is explained in docs/program/terminal.md.

import type { EngineInterface } from 'claude-code'

import type { Picture, Piece, Shown } from '../types'

const VERSION = 1

/** Somebody who draws more than this isn't us. */
const MOST = { wide: 40, high: 16, pictures: 64, name: 40 }

/**
 * Reads the text of the file. Who is `newer` when only a newer mod can show it, and `null` when there's nobody to show.
 * A broken file is one of a Clankemon that doesn't run. It never throws.
 */
export function shownIn(text: string): { isRunning: boolean; who: Shown | 'newer' | null } {
  let isRunning = false

  try {
    const now = JSON.parse(text)
    isRunning = now.is_running === true && typeof now.version === 'number'

    if (isRunning && now.version > VERSION) {
      return { isRunning, who: 'newer' }
    }
    const isSomebody = isRunning && (now.who === 'clankemon' || now.who === 'egg')

    return { isRunning, who: isSomebody ? shown(now) : null }
  } catch {
    return { isRunning, who: null }
  }
}

function shown(now: any): Shown | null {
  const { wide, high, moves } = now
  const does = Array.isArray(moves[now.does]) ? String(now.does) : 'idle'
  const all: any[] = moves[does].slice(0, MOST.pictures)
  const isFine = isCount(wide, MOST.wide) && isCount(high, MOST.high) && all.length > 0

  if (!isFine) {
    return null
  }

  return {
    name: words(now.name),
    says: words(now.says),
    does,
    wide,
    high,
    eyes: eyes(moves.idle, wide, high),
    pictures: all.map(picture => drawn(picture, wide, high)),
  }
}

function words(value: unknown): string {
  return typeof value === 'string' ? value.replace(/\p{C}/gu, '').slice(0, MOST.name) : ''
}

function isCount(value: unknown, most: number): boolean {
  return Number.isInteger(value) && Number(value) > 0 && Number(value) <= most
}

/** Only what blinks changes while it stands there, so that's where its eyes are. */
function eyes(idle: any[], wide: number, high: number): Shown['eyes'] {
  const lines = (picture: any): string[] => picture.lines.map(String)
  const first = lines(idle[0])

  for (let row = 1; row < high; row += 1) {
    const other = idle.map(picture => lines(picture)[row] ?? '').find(line => line !== first[row])

    if (other !== undefined) {
      const columns = [...other].flatMap((c, i) => (c === first[row]?.[i] ? [] : [i]))

      return { row, column: Math.round(((columns[0] ?? 0) + (columns.at(-1) ?? 0)) / 2) }
    }
  }

  return { row: Math.floor(high / 2), column: Math.floor(wide / 2) }
}

function drawn(picture: any, wide: number, high: number): Picture {
  const rows = Array.from({ length: high }, (_, row) => {
    const line = String(picture.lines[row] ?? '')

    return [...line.replace(/[^ -~]/g, ' ').padEnd(wide).slice(0, wide)]
  })
  const colors = rows.map(row => row.map(() => ''))

  for (const [row, column, count, color] of picture.colors ?? []) {
    if (/^#[0-9a-f]{6}$/i.test(color)) {
      colors[row]?.fill(color, column, column + count)
    }
  }

  const ms = Math.min(Math.max(Number(picture.ms) || 0, 100), 60_000)

  return { ms, rows: rows.map((row, y) => pieces(row, colors[y] ?? [])) }
}

/** You don't see the color of a space, so it never starts a new piece. */
function pieces(row: string[], colors: string[]): Piece[] {
  const all: Piece[] = []

  row.forEach((c, x) => {
    const last = all.at(-1)
    const color = c === ' ' ? last?.color : colors[x] || undefined

    if (last !== undefined && last.color === color) {
      last.text += c
    } else {
      all.push(color === undefined ? { text: c } : { text: c, color })
    }
  })

  return all
}

const FILE = '.clankemon/terminal/now.json'

/** Everywhere that the file can be. In WSL, Clankemon runs on Windows, and has its folder there. */
export async function places($: EngineInterface): Promise<string[]> {
  const own = await $.env.get('CLANKEMON_HOME')

  if (own) {
    return [`${own}/terminal/now.json`]
  }

  const homes = [await $.env.get('HOME'), await $.env.get('USERPROFILE')]

  if (await $.env.get('WSL_DISTRO_NAME')) {
    const people = await $.fs.list('/mnt/c/Users').catch(() => [])
    homes.push(...people.filter(one => one.kind === 'dir').map(one => `/mnt/c/Users/${one.name}`))
  }

  return homes.filter(home => !!home).map(home => `${home}/${FILE}`)
}
