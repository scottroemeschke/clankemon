import type { DocSummary } from '../shared/types.ts'

// What each page said the last time you marked it read. Kept in this browser.

const KEY = 'hub.seen'
type Seen = Record<string, { version: string; blocks: string[] }>

const load = (): Seen => JSON.parse(localStorage.getItem(KEY) ?? '{}')
const save = (seen: Seen) => localStorage.setItem(KEY, JSON.stringify(seen))
const record = (d: DocSummary) => ({ version: d.version, blocks: Object.values(d.blocks) })

/** The first visit starts from here, so nothing shows as changed before anything has. */
export function startFrom(docs: DocSummary[]) {
  if (!localStorage.getItem(KEY)) save(Object.fromEntries(docs.map((d) => [d.path, record(d)])))
}

export function markRead(doc: DocSummary) {
  save({ ...load(), [doc.path]: record(doc) })
}

export function hasChanged(doc: DocSummary): boolean {
  return load()[doc.path]?.version !== doc.version
}

export function changedLines(doc: DocSummary): number[] {
  if (!hasChanged(doc)) return []
  const before = new Set(load()[doc.path]?.blocks)
  return Object.entries(doc.blocks)
    .filter(([, hash]) => !before.has(hash))
    .map(([line]) => Number(line))
}
