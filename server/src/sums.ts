// What stays of the messages: how many, never which.

import { dayOf, forget } from './reports.ts'
import { weekOf } from './week.ts'

/** After this many weeks, a message is deleted. With the week it came in, that's three months. */
const KEEPS = 12

const WEEK = 7 * 86_400_000
/** Whoever sends one of these used it that week. Nobody sends both in the same week. */
const PEOPLE = "kind IN ('started', 'week')"

const of = (field: string) => `json_extract(body, '$.${field}')`
/** What's counted, where it is, and in which messages. The places of crashes aren't here: they're only in Sentry. */
const SUMS: [what: string, value: string, where: string, from?: string][] = [
  ['messages', 'kind', 'true'],
  ['system', of('system'), PEOPLE],
  ['version', of('version'), PEOPLE],
  ['build', of('build'), PEOPLE],
  ['ai', of('ai'), PEOPLE],
  ['connected', `iif(${of('connected')}, 'yes', 'no')`, "kind = 'started'"],
  ['agents', 'agent.value', "kind = 'week'", ", json_each(body, '$.agents') AS agent"],
  ['eggs', of('eggs'), "kind = 'week'"],
  ['ended_badly', `iif(${of('ended_badly')} > 0, 'yes', 'no')`, "kind = 'week'"],
  ['started_in', of('started_in'), "kind = 'week'"],
  ['crashes', of('version'), "kind = 'crash'"]
]

/** Counts the week again, as often as you want. */
async function count(db: D1Database, week: string) {
  const sums = SUMS.map(([what, value, where, from = '']) =>
    db
      .prepare(
        `INSERT INTO sums (week, what, value, count)
         SELECT ?1, ?2, CAST(${value} AS TEXT), count(*) FROM messages${from} WHERE week = ?1 AND ${where} GROUP BY 3`
      )
      .bind(week, what)
  )
  await db.batch([db.prepare('DELETE FROM sums WHERE week = ?').bind(week), ...sums])
}

/** The week that just ended needs it once more, and nothing arrives for older ones. */
export async function tidyUp(db: D1Database, now: number) {
  await count(db, weekOf(now - WEEK))
  await count(db, weekOf(now))
  await db.batch([
    db.prepare('DELETE FROM messages WHERE week < ?').bind(weekOf(now - KEEPS * WEEK)),
    db.prepare('DELETE FROM today WHERE day < ?').bind(dayOf(now)),
    forget(db, now)
  ])
}

/** How often somebody downloaded it, by system. */
export type Downloads = Record<string, number>

export type Numbers = {
  weeks: Record<string, Record<string, Record<string, number>>>
  /** Until the end of each week, so it only grows. */
  downloads: Record<string, Downloads>
}

/** The newest week first: `weeks['2027-W01'].system['windows-11']`. */
export async function numbers(db: D1Database): Promise<Numbers> {
  const { results } = await db
    .prepare('SELECT week, what, value, count FROM sums ORDER BY week DESC, what, count DESC, value')
    .all<{ week: string; what: string; value: string; count: number }>()
  const weeks: Numbers['weeks'] = {}
  for (const { week, what, value, count } of results) ((weeks[week] ??= {})[what] ??= {})[value] = count
  const { results: counted } = await db
    .prepare('SELECT week, system, count FROM downloads ORDER BY week DESC, system')
    .all<{ week: string; system: string; count: number }>()
  const downloads: Numbers['downloads'] = {}
  for (const { week, system, count } of counted) (downloads[week] ??= {})[system] = count
  return { weeks, downloads }
}
