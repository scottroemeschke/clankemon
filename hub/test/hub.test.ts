import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import http from 'node:http'
import net from 'node:net'
import os from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import type { HubState, Thread } from '../shared/types.ts'
import { locate } from '../web/anchors.ts'
import { changeBars, stack } from '../web/layout.ts'
import { buildLists } from '../web/queue.ts'

const docs = fs.mkdtempSync(path.join(os.tmpdir(), 'hub-'))
process.env.HUB_DOCS = docs
const page = path.join(docs, 'spec', 'page.md')
fs.mkdirSync(path.dirname(page))
fs.writeFileSync(
  page,
  `# Page

## Dice (proposed for now)

Rolls are shown. See [the rest](other.md#more), and [the code](../../server/README.md).

> **Under the hood:** code rolls them.

> A plain quote.

**Open:** who rolls them?

## Decided

## Settled in part (proposed in detail)

## Open

- **Can you draw?** Proposed: later.
  - A nested point
- Second question

\`\`\`mermaid
flowchart LR
  a --> b
\`\`\`

![A screen](screen.svg)

![Tugg, baby](sounds/tugg.wav)

![Tugg walks](tugg.mp4)

<script>alert(1)</script>
`
)

const { insideDocs } = await import('../server/paths.ts')
const { listDocs, plainText, renderDoc } = await import('../server/docs.ts')
const threads = await import('../server/threads.ts')
const { watchTree } = await import('../server/watch.ts')
const { createGate, phoneKey } = await import('../server/phone.ts')

const slice = (text: string, at: { start: number; end: number } | null) =>
  at && text.slice(at.start, at.end)

test('finds a quote again after text is added above it', () => {
  const text = 'New opening line.\n\nThe guard turns\naround slowly.'
  assert.equal(slice(text, locate(text, { quote: 'guard turns around' })), 'guard turns\naround')
})

test('uses the words around a repeated phrase to pick the right one', () => {
  const text = 'Roll the dice to climb. Roll the dice to hide.'
  const at = locate(text, { quote: 'Roll the dice', prefix: 'to climb. ', suffix: ' to hide.' })
  assert.equal(at?.start, 24)
})

test('says so when the words are gone', () => {
  assert.equal(locate('Something else entirely', { quote: 'the guard' }), null)
})

test('stacks comments without overlap, keeping the active one beside its text', () => {
  const boxes = ['a', 'b', 'c'].map((id) => ({ id, want: 300, height: 100 }))
  const tops = stack(boxes, 'b')
  assert.equal(tops.get('b'), 300)
  assert.equal(tops.get('a'), 190)
  assert.equal(tops.get('c'), 410)
})

test('never stacks a comment off the top of the page', () => {
  const boxes = ['a', 'b'].map((id) => ({ id, want: 0, height: 100 }))
  const tops = stack(boxes, 'b')
  assert.equal(tops.get('a'), 0)
  assert.equal(tops.get('b'), 110)
})

test('draws one bar beside neighbors that changed, and breaks it at one that did not', () => {
  const block = (top: number, bottom: number, changed: boolean) => ({ top, bottom, changed })
  assert.deepEqual(
    changeBars([
      block(0, 20, true),
      block(26, 50, true),
      block(60, 80, false),
      block(90, 100, true),
    ]),
    [
      { top: 0, height: 50 },
      { top: 90, height: 10 },
    ]
  )
  assert.deepEqual(changeBars([block(0, 20, false)]), [])
})

test('reads marks and open questions out of a page', () => {
  const [doc] = listDocs()
  assert.deepEqual(
    doc?.sections.map((s) => [s.title, s.mark]),
    [
      ['Dice', 'proposed'],
      ['Decided', null],
      ['Settled in part', 'proposed'],
      ['Open', 'open'],
    ]
  )
  assert.deepEqual(
    doc?.questions.map((q) => q.text),
    ['who rolls them?', 'Can you draw? Proposed: later.', 'Second question']
  )
})

test('renders links, diagrams and images, and never raw HTML', () => {
  const html = renderDoc('spec/page.md')?.html ?? ''
  assert.match(html, /href="#\/spec\/other\.md\?at=more"/)
  assert.match(html, /<a title="[^"]*\.\.\/server\/README\.md">the code</, 'what is not a page has no link')
  assert.match(html, /data-mermaid="flowchart LR/)
  assert.match(html, /src="\/files\/spec\/screen\.svg/)
  assert.match(html, /id="dice-proposed-for-now"/)
  assert.equal(html.match(/<blockquote[^>]*class="hood"/g)?.length, 1)
  assert.match(html, /<span class="caption">A screen</)
  assert.ok(plainText('![A screen](screen.svg)').includes('A screen'))
  assert.match(
    html,
    /<button type="button" class="sound" data-sound="\/files\/spec\/sounds\/tugg\.wav">Tugg, baby</
  )
  assert.match(html, /<video src="\/files\/spec\/tugg\.mp4\?v=[^"]*" aria-label="Tugg walks" controls/)
  assert.doesNotMatch(html, /<script>/)
})

test('sorts pages into a group for each folder, in the order that a README links to them', () => {
  const made: Record<string, string> = {
    'README.md': '# All docs\n\n[Tracker](tracker.md), [spec](spec/page.md)\n',
    'about.md': '# About\n',
    'tracker.md': '# Tracker\n\nSee [research](notes/) and [nothing](missing/).\n',
    'program/README.md':
      '# The program\n\n[A question](eggs.md#open), [Talking](talking.md), [Eggs](eggs.md)\n',
    'program/eggs.md': '# Eggs\n\n## Open\n\n- **How many?** Three.\n',
    'program/talking.md': '# Talking\n',
    'notes/deep/01.md': '# One\n',
    'notes/00.md': '# Findings\n',
  }
  for (const [name, text] of Object.entries(made)) {
    fs.mkdirSync(path.dirname(path.join(docs, name)), { recursive: true })
    fs.writeFileSync(path.join(docs, name), text)
  }
  try {
    const all = listDocs()
    assert.deepEqual(
      all.map((d) => [d.group, d.path]),
      [
        ['', 'README.md'],
        ['', 'tracker.md'],
        ['', 'about.md'],
        ['spec', 'spec/page.md'],
        ['program', 'program/README.md'],
        ['program', 'program/talking.md'],
        ['program', 'program/eggs.md'],
        ['notes', 'notes/00.md'],
        ['notes', 'notes/deep/01.md'],
      ]
    )
    assert.equal(all.find((d) => d.path === 'program/eggs.md')?.questions[0]?.text, 'How many? Three.')
    const html = renderDoc('tracker.md')?.html ?? ''
    assert.match(html, /href="#\/notes\/00\.md"/)
    assert.doesNotMatch(html, /href="[^"]*missing/)
  } finally {
    for (const name of ['README.md', 'about.md', 'tracker.md', 'program', 'notes'])
      fs.rmSync(path.join(docs, name), { recursive: true })
  }
})

test('puts notes at the bottom, and closes each entry of the appendix', () => {
  fs.writeFileSync(
    path.join(docs, 'spec/notes.md'),
    '# Notes\n\nIt works.[^log] Twice.[^log]\n\n## Appendix\n\n### First log\n\nLine one\n\n### Second log\n\nLine two\n\n[^log]: See [the log](#first-log).\n'
  )
  const html = renderDoc('spec/notes.md')?.html ?? ''
  assert.equal(html.match(/<details>/g)?.length, 2)
  assert.equal(html.match(/<\/details>/g)?.length, 2)
  assert.match(html, /<details>\s*<summary>\s*<h3[^>]*id="first-log"/)
  assert.ok(html.lastIndexOf('</details>') < html.indexOf('class="notes"'))
  assert.match(html, /id="fnref1" href="#\/spec\/notes\.md\?at=fn1"/)
  assert.match(html, /id="fnref1-1"/)
  assert.match(html, /<li id="fn1">/)
  assert.match(html, /href="#\/spec\/notes\.md\?at=first-log"/)
  fs.rmSync(path.join(docs, 'spec/notes.md'))
})

test('a phone gets in with the key only, and guessing is slowed down', () => {
  const key = phoneKey()
  assert.equal(phoneKey(), key)
  let time = 0
  const gate = createGate(key, () => time)
  const withCookie = (cookie?: string) => gate.knows({ headers: { cookie } } as never)
  assert.equal(withCookie(), false)
  assert.equal(withCookie('docs_hub_key='), false)
  assert.equal(withCookie(`docs_hub_key=${key.slice(1)}`), false)

  const typed = gate.unlock(` ${key.slice(0, 4).toUpperCase()} ${key.slice(4)}`)
  assert.ok('cookie' in typed)
  assert.equal(withCookie(typed.cookie.split(';')[0]), true)

  for (let i = 0; i < 10; i++) assert.ok('error' in gate.unlock('wrong'))
  assert.ok('error' in gate.unlock(key))
  time += 61_000
  assert.ok('cookie' in gate.unlock(key))
})

test('keeps file access inside the docs folder', () => {
  assert.equal(insideDocs('../secret.md'), null)
  assert.equal(insideDocs('/etc/passwd'), null)
  assert.ok(insideDocs('spec/page.md'))
})

test('a comment goes to the agent, comes back with its edits, and only then can be resolved', () => {
  const { id } = threads.createThread(
    'you',
    'spec/page.md',
    { kind: 'text', quote: 'Rolls are shown.' },
    'Hidden rolls too?'
  )
  threads.startWork(id)
  fs.writeFileSync(
    page,
    fs.readFileSync(page, 'utf8').replace('Rolls are shown.', 'Most rolls are shown.')
  )
  const answered = threads.replyAsAgent(id, 'Yes, added.', {
    addressed: true,
    quote: 'Most rolls are shown.',
  })
  assert.equal(answered.state, 'you')
  assert.equal(answered.workingSince, undefined)
  const change = answered.messages.at(-1)?.changes?.[0]
  assert.match(change?.before ?? '', /^Rolls are shown/)
  assert.match(change?.after ?? '', /^Most rolls are shown/)
  assert.ok(plainText(fs.readFileSync(page, 'utf8')).includes('Most rolls are shown.'))

  assert.equal(threads.replyAsYou(id, 'Which ones?').state, 'agent')
  assert.throws(() => threads.remove(id), /already replied/)
  assert.equal(threads.resolve(id).state, 'resolved')
  assert.equal(threads.reopen(id).state, 'agent')
})

test('a question leaves the open list while someone is discussing it', () => {
  const state: HubState = {
    docs: listDocs(),
    threads: [],
    presence: 'away',
  }
  const about = (s: Thread['state']): Thread => ({
    id: 'aaaaaa',
    doc: 'spec/page.md',
    anchor: { kind: 'text', quote: 'Open: who rolls them?' },
    state: s,
    createdAt: '',
    messages: [],
  })
  assert.equal(buildLists(state).questions.length, 3)
  assert.equal(buildLists({ ...state, threads: [about('agent')] }).questions.length, 2)
  assert.equal(buildLists({ ...state, threads: [about('resolved')] }).questions.length, 3)
})

test('a comment can follow its text to another page', () => {
  const { id } = threads.createThread('you', 'spec/page.md', { kind: 'page' }, 'Hexes')
  const moved = threads.moveThread(id, 'spec/other.md', 'It is a hex grid')
  assert.equal(moved.doc, 'spec/other.md')
  assert.deepEqual(moved.anchor, { kind: 'text', quote: 'It is a hex grid' })
  assert.equal(moved.messages.length, 1)
})

test('notices a file each time it is replaced, and files in new folders', async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'hub-watch-'))
  let seen = 0
  const stop = watchTree(root, () => seen++)
  const settle = () => new Promise((r) => setTimeout(r, 250))
  const replace = (file: string, text: string) => {
    fs.writeFileSync(`${file}.tmp`, text)
    fs.renameSync(`${file}.tmp`, file)
  }
  for (const [i, text] of ['one', 'two', 'three', 'four'].entries()) {
    replace(path.join(root, 'thread.json'), text)
    await settle()
    assert.equal(seen, i + 1)
  }
  fs.mkdirSync(path.join(root, 'new'))
  await settle()
  replace(path.join(root, 'new', 'page.md'), 'hello')
  await settle()
  assert.equal(seen, 6)
  stop()
})

test('answers only its own page, sends nothing from outside of the docs, and survives bad requests', async () => {
  const port = 20_000 + Math.floor(Math.random() * 20_000)
  const server = spawn(process.execPath, [path.join(import.meta.dirname, '../server/index.ts'), '--phone'], {
    env: { ...process.env, HUB_PORT: String(port) },
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const ask = (wanted: string, headers: http.OutgoingHttpHeaders = {}, body?: string) =>
    new Promise<number>((done, failed) => {
      const options = { port, path: wanted, headers, method: body ? 'POST' : 'GET' }
      const req = http.request(options, (res) => {
        res.resume()
        done(res.statusCode ?? 0)
      })
      req.on('error', failed)
      req.end(body)
    })
  try {
    // The last line is about the phone, and has its key.
    await new Promise<void>((ready) =>
      server.stdout.on('data', (line) => String(line).includes('For your phone') && ready())
    )
    assert.equal(await ask('/'), 200)
    assert.equal(await ask('/api/state', { host: 'elsewhere.example' }), 403)

    const comment = JSON.stringify({ doc: 'spec/page.md', anchor: { kind: 'page' }, text: 'Hi' })
    const json = { 'content-type': 'application/json' }
    assert.equal(await ask('/api/threads', json, comment), 403, 'without an origin')
    const other = { ...json, origin: 'http://elsewhere.example' }
    assert.equal(await ask('/api/threads', other, comment), 403)
    const own = { ...json, host: `localhost:${port}`, origin: `http://localhost:${port}` }
    assert.equal(await ask('/api/threads', own, comment), 201)

    const [secret] = fs.readdirSync(path.join(docs, '.threads')).filter((f) => f.endsWith('.json'))
    fs.writeFileSync(path.join(docs, '..', 'hub-secret.svg'), '<svg/>')
    for (const wanted of [
      `/files/.threads/${secret}`,
      '/files/.threads/.work/phone-key',
      '/files/..%2fhub-secret.svg',
      '/..%2f..%2fserver/index.ts',
      '/..%2f..%2fpackage.json',
      '/api/doc?path=../README.md',
      '/@fs/etc/passwd',
      '/__open-in-editor?file=README.md',
    ])
      assert.equal(await ask(wanted), 404, wanted)

    for (const broken of ['/files/%', '/%', '//']) assert.ok((await ask(broken)) >= 400, broken)
    // Without the key, and gone before the end.
    await new Promise((gone) => {
      const phone = net.connect(port + 1, '127.0.0.1', () => {
        phone.write('POST /unlock HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\nkey=', () =>
          setTimeout(() => phone.resetAndDestroy(), 100)
        )
      })
      phone.on('close', gone).on('error', () => {})
    })
    assert.equal(await ask('/'), 200, 'it still runs')
  } finally {
    server.kill()
    fs.rmSync(path.join(docs, '..', 'hub-secret.svg'), { force: true })
  }
})
