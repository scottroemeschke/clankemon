import { randomInt } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { diffLines } from 'diff'
import type { Anchor, Change, Message, Presence, Thread } from '../shared/types.ts'
import { listDocs, readSource } from './docs.ts'
import { THREADS, WORK } from './paths.ts'

// One JSON file per thread, so the web server and the agent's command line can both write
// without stepping on each other.

const ID = /^[a-z0-9]{6}$/
const now = () => new Date().toISOString()

function fileFor(id: string): string {
  if (!ID.test(id)) throw new Error(`Not a thread id: ${id}`)
  return path.join(THREADS, `${id}.json`)
}

/** The folder ignores itself, so nobody publishes comments or the phone's key by accident. */
export function prepareThreads() {
  fs.mkdirSync(WORK, { recursive: true })
  fs.writeFileSync(path.join(THREADS, '.gitignore'), '*\n')
}

function writeJson(file: string, value: unknown) {
  prepareThreads()
  const temp = `${file}.${process.pid}.tmp`
  fs.writeFileSync(temp, `${JSON.stringify(value, null, 2)}\n`)
  fs.renameSync(temp, file)
}

export function allThreads(): Thread[] {
  if (!fs.existsSync(THREADS)) return []
  return fs
    .readdirSync(THREADS)
    .filter((f) => ID.test(f.replace(/\.json$/, '')) && f.endsWith('.json'))
    .map((f) => JSON.parse(fs.readFileSync(path.join(THREADS, f), 'utf8')) as Thread)
    .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
}

export function getThread(id: string): Thread | null {
  const file = fileFor(id)
  return fs.existsSync(file) ? (JSON.parse(fs.readFileSync(file, 'utf8')) as Thread) : null
}

function update(id: string, change: (t: Thread) => void): Thread {
  const thread = getThread(id)
  if (!thread) throw new Error(`No thread ${id}`)
  change(thread)
  writeJson(fileFor(id), thread)
  return thread
}

export function createThread(by: Message['by'], doc: string, anchor: Anchor, text: string): Thread {
  const letters = 'abcdefghjkmnpqrstuvwxyz23456789'
  const id = Array.from({ length: 6 }, () => letters[randomInt(letters.length)]).join('')
  const thread: Thread = {
    id,
    doc,
    anchor,
    state: by === 'you' ? 'agent' : 'you',
    createdAt: now(),
    messages: [{ by, at: now(), text }],
  }
  writeJson(fileFor(id), thread)
  return thread
}

/** A follow-up always hands the thread back to the agent, even one that was resolved. */
export function replyAsYou(id: string, text: string): Thread {
  return update(id, (t) => {
    t.messages.push({ by: 'you', at: now(), text })
    t.state = 'agent'
    delete t.workingSince
  })
}

export function resolve(id: string): Thread {
  return update(id, (t) => {
    t.state = 'resolved'
    delete t.workingSince
  })
}

export function reopen(id: string): Thread {
  return update(id, (t) => {
    t.state = t.messages.at(-1)?.by === 'agent' ? 'you' : 'agent'
  })
}

export function remove(id: string) {
  const thread = getThread(id)
  if (thread?.messages.some((m) => m.by === 'agent')) throw new Error('The agent has already replied')
  fs.rmSync(fileFor(id), { force: true })
}

const snapshotFile = (id: string) => path.join(WORK, `before-${id}.json`)

/** When a text moves to another page, its comment goes with it. */
export function moveThread(id: string, doc: string, quote: string): Thread {
  return update(id, (t) => {
    t.doc = doc
    t.anchor = { kind: 'text', quote }
  })
}

/** Remember every page as it is now, so the reply can show what changed. */
export function startWork(id: string): Thread {
  const pages = Object.fromEntries(listDocs().map((d) => [d.path, readSource(d.path) ?? '']))
  writeJson(snapshotFile(id), pages)
  setPresence('working')
  return update(id, (t) => {
    t.workingSince = now()
  })
}

export function changesBetween(
  before: Record<string, string>,
  after: Record<string, string>
): Change[] {
  const changes: Change[] = []
  for (const doc of new Set([...Object.keys(before), ...Object.keys(after)])) {
    let old = ''
    let fresh = ''
    const flush = () => {
      if (old.trim() || fresh.trim()) changes.push({ doc, before: old.trim(), after: fresh.trim() })
      old = ''
      fresh = ''
    }
    for (const part of diffLines(before[doc] ?? '', after[doc] ?? '')) {
      if (part.removed) old += part.value
      else if (part.added) fresh += part.value
      else flush()
    }
    flush()
  }
  return changes.slice(0, 20).map((c) => ({
    ...c,
    before: c.before.slice(0, 2000),
    after: c.after.slice(0, 2000),
  }))
}

export function replyAsAgent(
  id: string,
  text: string,
  options: { addressed: boolean; quote?: string }
): Thread {
  const snapshot = snapshotFile(id)
  let changes: Change[] = []
  if (fs.existsSync(snapshot)) {
    const before = JSON.parse(fs.readFileSync(snapshot, 'utf8')) as Record<string, string>
    const after = Object.fromEntries(listDocs().map((d) => [d.path, readSource(d.path) ?? '']))
    changes = changesBetween(before, after)
    fs.rmSync(snapshot)
  }
  return update(id, (t) => {
    t.messages.push({
      by: 'agent',
      at: now(),
      text,
      ...(options.addressed && { addressed: true }),
      ...(changes.length > 0 && { changes }),
    })
    if (options.quote) t.anchor = { kind: 'text', quote: options.quote }
    t.state = 'you'
    delete t.workingSince
  })
}

const presenceFile = path.join(WORK, 'presence.json')

export function setPresence(presence: Presence) {
  writeJson(presenceFile, { presence, at: Date.now() })
}

/** Presence expires on its own, so a session that ends abruptly reads as away. */
export function getPresence(): Presence {
  try {
    const { presence, at } = JSON.parse(fs.readFileSync(presenceFile, 'utf8'))
    const limit = presence === 'working' ? 15 * 60_000 : 15_000
    return Date.now() - at < limit ? presence : 'away'
  } catch {
    return 'away'
  }
}
