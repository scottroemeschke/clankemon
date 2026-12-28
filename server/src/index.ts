// What Clankemon sends arrives here, if somebody said yes. See docs/program/analytics.md.
//
// POST /send     one message
// GET  /numbers  the sums, for everybody
// GET  /         the same as a page

import { type Crash, check, type Message } from './messages.ts'
import { page } from './page.ts'
import { handOver } from './sentry.ts'
import { numbers, tidyUp } from './sums.ts'
import { weekOf } from './week.ts'

/** A crash with all its names has about 5 KB. */
const LONGEST = 16_000
/** Of one place, in one week. Sentry's free plan has 5,000 a month, and nobody needs the same crash more often. */
const SAME_CRASH = 100
/** So one hour with many crashes doesn't take all requests that a Worker may make. */
const AT_ONCE = 40

type Settings = Env & { SENTRY_DSN?: string }

export default {
  async fetch(request, env, context): Promise<Response> {
    try {
      const { pathname } = new URL(request.url)
      if (pathname === '/send') {
        return request.method === 'POST' ? await receive(request, env, context) : no(405)
      }
      if (request.method !== 'GET') return no(pathname === '/' || pathname === '/numbers' ? 405 : 404)
      const headers = { 'cache-control': 'public, max-age=600', 'x-content-type-options': 'nosniff' }
      if (pathname === '/numbers') {
        return Response.json(await numbers(env.DB), { headers: { ...headers, 'access-control-allow-origin': '*' } })
      }
      if (pathname === '/') {
        const policy = { 'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'" }
        const html = { ...headers, ...policy, 'content-type': 'text/html; charset=utf-8' }
        return new Response(page(await numbers(env.DB)), { headers: html })
      }
      return no(404)
    } catch (error) {
      say('it broke', error)
      return no(503)
    }
  },

  async scheduled(event, env): Promise<void> {
    await tidyUp(env.DB, event.scheduledTime)
    if (!env.SENTRY_DSN) return
    const { results } = await env.DB.prepare('SELECT body FROM messages WHERE waits = 1 LIMIT ?')
      .bind(AT_ONCE)
      .all<{ body: string }>()
    for (const { body } of results) await toSentry(JSON.parse(body), env)
  }
} satisfies ExportedHandler<Settings>

async function receive(request: Request, env: Settings, context: ExecutionContext): Promise<Response> {
  // It's only looked at here, to slow somebody down, and it isn't saved.
  const { success } = await env.SLOWLY.limit({ key: network(request.headers.get('cf-connecting-ip') ?? '') })
  if (!success) return no(429, { 'retry-after': '60' })
  if (Number(request.headers.get('content-length') ?? LONGEST + 1) > LONGEST) return no(413)
  let sent: unknown
  try {
    sent = await request.json()
  } catch {
    return Response.json({ wrong: 'everything' }, { status: 400 })
  }
  const checked = check(sent)
  if ('wrong' in checked) return Response.json(checked, { status: 400 })
  const { message } = checked
  if ((await save(message, env)) && isCrash(message)) context.waitUntil(toSentry(message, env))
  return new Response(null, { status: 204 })
}

/** Says if it's new. If the answer to the first try got lost, the program sends it again. */
async function save(message: Message, env: Settings): Promise<boolean> {
  const week = weekOf(Date.now())
  let waits = 0
  if (isCrash(message)) {
    const same = await env.DB.prepare(
      "SELECT count(*) AS count FROM messages WHERE week = ? AND kind = 'crash' AND json_extract(body, '$.place') = ?"
    )
      .bind(week, message.place)
      .first<number>('count')
    waits = Number((same ?? 0) < SAME_CRASH)
  }
  const { meta } = await env.DB.prepare(
    'INSERT OR IGNORE INTO messages (once, week, kind, body, waits) VALUES (?, ?, ?, ?, ?)'
  )
    .bind(message.once, week, message.message, JSON.stringify(message), waits)
    .run()
  return meta.changes > 0
}

function isCrash(message: Message): message is Crash {
  return message.message === 'crash'
}

/** If it doesn't work, it stays in the database, and the next hour tries again. */
async function toSentry(crash: Crash, env: Settings) {
  if (!env.SENTRY_DSN) return
  try {
    const week = await env.DB.prepare('SELECT week FROM messages WHERE once = ? AND waits = 1')
      .bind(crash.once)
      .first<string>('week')
    if (week && (await handOver(crash, week, env.SENTRY_DSN, Date.now()))) {
      await env.DB.prepare('UPDATE messages SET waits = 0 WHERE once = ?').bind(crash.once).run()
    }
  } catch (error) {
    say('Sentry can’t be reached', error)
  }
}

/** With IPv6, everybody has a whole network of addresses, and could use a new one each time. */
function network(address: string): string {
  if (!address.includes(':')) return address
  const [start = '', end] = address.split('::')
  const [left, right] = [start, end ?? ''].map((part) => part.split(':').filter(Boolean)) as [string[], string[]]
  const missing = end === undefined ? 0 : 8 - left.length - right.length
  return [...left, ...Array(Math.max(missing, 0)).fill('0'), ...right].slice(0, 4).join(':')
}

function no(status: number, headers?: HeadersInit): Response {
  return new Response(null, { status, headers })
}

/** Only what kind of problem it is. Its text could have something of the message in it. */
function say(what: string, error: unknown) {
  console.error(`${what}: ${error instanceof Error ? error.name : 'something'}`)
}
