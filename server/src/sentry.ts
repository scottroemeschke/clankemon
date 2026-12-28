// A crash, as an event for Sentry. The program doesn't know Sentry, and Sentry only knows this Worker: we write every
// field here ourselves, so nothing else can get there.
//
// The program already knows the names and lines of its functions, so Sentry doesn't have to look them up, and nobody has
// to give it any files.

import type { Crash } from './messages.ts'

const SYSTEMS: Record<string, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' }

/** `crates/clankemon/src/game.rs:308` */
function at(place = '') {
  const [, filename, line] = /^(.*):(\d+)$/.exec(place) ?? []
  return filename ? { filename, lineno: Number(line) } : {}
}

/** `week` is when it arrived. Sentry may only get it much later. */
export function eventOf(crash: Crash, week: string, now: number) {
  const [family = '', version = ''] = crash.system.split(/-(.*)/)
  const frames = crash.frames.map(({ function: name, place }) => ({
    function: name,
    ...at(place),
    // The rest are libraries. Sentry folds them up, and they don't decide which crashes are the same.
    in_app: /^<?&?clankemon/.test(name)
  }))
  return {
    event_id: crash.once,
    timestamp: now / 1000,
    platform: 'native',
    level: 'fatal',
    release: `clankemon@${crash.version}`,
    environment: crash.build,
    transaction: at(crash.place).filename,
    tags: { system: crash.system, part: crash.part, place: crash.place, week },
    contexts: { os: { name: SYSTEMS[family] ?? 'other', version } },
    exception: {
      values: [
        {
          type: 'panic',
          value: crash.reason,
          mechanism: { type: 'panic', handled: false },
          // Sentry wants the oldest call first. Without names, all we know is where it was.
          stacktrace: { frames: frames.length ? frames.toReversed() : [{ ...at(crash.place), in_app: true }] }
        }
      ]
    },
    // With names, Sentry groups by them, also when the lines move. Without them, the same place is the same crash.
    ...(!frames.length && { fingerprint: [crash.place, crash.reason] }),
    // It must not take the address of whoever hands it over for the one of a person.
    sdk: { name: 'clankemon-server', version: '1', settings: { infer_ip: 'never' } }
  }
}

/** Says if Sentry has it now, or never will. If not, it's worth another try. */
export async function handOver(crash: Crash, week: string, dsn: string, now: number): Promise<boolean> {
  const { protocol, username, host, pathname } = new URL(dsn)
  const event = JSON.stringify(eventOf(crash, week, now))
  const answer = await fetch(`${protocol}//${host}/api${pathname}/envelope/`, {
    method: 'POST',
    headers: {
      'content-type': 'application/x-sentry-envelope',
      'x-sentry-auth': `Sentry sentry_version=7, sentry_client=clankemon-server/1, sentry_key=${username}`
    },
    body: `${JSON.stringify({ event_id: crash.once })}\n${JSON.stringify({ type: 'event' })}\n${event}\n`
  })
  await answer.body?.cancel()
  if (answer.ok) return true
  console.error(`Sentry said ${answer.status}`)
  // It doesn't want this one, and it won't want it tomorrow.
  return answer.status === 400 || answer.status === 413
}
