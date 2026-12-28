// Looks at the file once a second, and keeps who's on your desktop.

import { atom, read, update } from 'claude-code'
import type { EngineInterface, Timer } from 'claude-code'

import type { Shown } from '../types'
import { places, shownIn } from './file.js'

const shown = atom({ plugin: 'clankemon', key: 'shown' } as const, null as Shown | null)

const EVERY = 1000
/** While it runs, it touches its file every 30 seconds, also when nothing changes. */
const GONE_AFTER = 90_000
/** While it isn't running, we only look every five seconds. */
const LOOKS_WHILE_GONE = 5

/** The file of a Clankemon that runs. */
let file: string | undefined
/** When each file changed, as far as we saw it. */
const changed = new Map<string, number>()
/** So many looks ago, something changed. We don't compare clocks: the ones of Windows and WSL drift apart. */
let quiet = 0
let looks = 0
let isLooking = false
let isNewer = false
let timer: Timer | undefined

/** Who's on your desktop. What draws with it is drawn again when that changes. */
export async function whoIsThere($: EngineInterface): Promise<Shown | null> {
  return read($, shown)
}

export function isWatching(): boolean {
  return timer !== undefined
}

/** Whether only a newer mod could show it. */
export function isTooNew(): boolean {
  return isNewer
}

export async function start($: EngineInterface) {
  looks = 0
  await look($).catch(() => undefined)
  timer ??= $.clock.every(EVERY, async () => {
    if (isLooking) {
      return
    }
    isLooking = true
    await look($).catch(() => undefined)
    isLooking = false
  })
}

export async function stop($: EngineInterface) {
  timer?.cancel()
  timer = file = undefined
  await update($, shown, () => null)
}

async function look($: EngineInterface) {
  if (file === undefined) {
    looks += 1

    return looks % LOOKS_WHILE_GONE === 1 ? show($, await find($)) : undefined
  }
  const at = await changeOf($, file)
  quiet += 1

  if (at === undefined || quiet * EVERY > GONE_AFTER) {
    return show($, undefined)
  }

  if (at !== changed.get(file)) {
    changed.set(file, at)
    await show($, file)
  }
}

async function changeOf($: EngineInterface, place: string): Promise<number | undefined> {
  return (await $.fs.stat(place).catch(() => undefined))?.mtimeMs
}

async function find($: EngineInterface): Promise<string | undefined> {
  const now = await $.clock.now()
  let newest: { place: string; at: number } | undefined

  for (const place of await places($)) {
    const at = await changeOf($, place)

    if (at === undefined) {
      continue
    }
    const before = changed.get(place)
    changed.set(place, at)
    const isAlive = now - at < GONE_AFTER || (before !== undefined && before !== at)

    if (isAlive && at > (newest?.at ?? 0)) {
      newest = { place, at }
    }
  }

  return newest?.place
}

async function show($: EngineInterface, place: string | undefined) {
  const text = place === undefined ? '' : await $.fs.read(place).catch(() => '')
  const { isRunning, who } = shownIn(text)
  file = isRunning ? place : undefined
  isNewer = who === 'newer'
  quiet = 0
  const next = who === 'newer' ? null : who

  if (JSON.stringify(next) !== JSON.stringify(await read($, shown))) {
    await update($, shown, () => next)
  }
}
