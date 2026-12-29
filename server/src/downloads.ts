// How often somebody downloaded a version. GitHub counts that by itself, for everybody to see, and it needs no key. Next
// to who said yes, it gives an idea of how many didn't.

import type { Downloads } from './sums.ts'
import { weekOf } from './week.ts'

const RELEASES = 'https://api.github.com/repos/scottroemeschke/clankemon/releases?per_page=100'
/** What our files are called, see release.yml. The checksums and the rest don't count. */
const FILES: [system: string, name: RegExp][] = [
  ['windows', /^Clankemon-Setup-.+\.exe$/],
  ['linux', /^Clankemon-.+-linux-.+\.tar\.gz$/],
  ['mac', /^Clankemon-.+-mac-.+\.zip$/]
]

/** All downloads until now, by system. Nothing if GitHub's answer isn't what we know. */
export function countedIn(releases: unknown): Downloads | undefined {
  if (!Array.isArray(releases)) return
  const all: Downloads = { windows: 0, linux: 0, mac: 0 }
  for (const release of releases) {
    for (const { name, download_count: count } of Array.isArray(release?.assets) ? release.assets : []) {
      const system = FILES.find(([, looks]) => typeof name === 'string' && looks.test(name))?.[0]
      if (system && Number.isSafeInteger(count) && count > 0) all[system]! += count
    }
  }
  return all
}

/**
 * GitHub only answers 60 times an hour for each address, and many Workers share one. So sometimes it says no, and then
 * the next hour tries again.
 */
export async function askGitHub(db: D1Database, now: number) {
  const headers = { accept: 'application/vnd.github+json', 'user-agent': 'clankemon-counts' }
  const answer = await fetch(RELEASES, { headers, signal: AbortSignal.timeout(10_000) })
  const all = answer.ok ? countedIn(await answer.json()) : void (await answer.body?.cancel())
  if (!all) return
  const save = db.prepare(
    `INSERT INTO downloads (week, system, count) VALUES (?, ?, ?)
     ON CONFLICT DO UPDATE SET count = max(count, excluded.count)`
  )
  await db.batch(Object.entries(all).map(([system, count]) => save.bind(weekOf(now), system, count)))
}
