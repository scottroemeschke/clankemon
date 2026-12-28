import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import MarkdownIt from 'markdown-it'
import footnotes from 'markdown-it-footnote'
import type { DocSummary, Mark, Question, RenderedDoc, Section } from '../shared/types.ts'
import { DOCS, insideDocs } from './paths.ts'

type Token = ReturnType<InstanceType<typeof MarkdownIt>['parse']>[number]
interface Env {
  path: string
  version: string
  diagrams?: number
}

const MARK = /\s*\(((proposed|open)\b[^)]*)\)\s*$/i
const PAGE_MARK = /^(proposed|open)( throughout)?\.$/i

/** GitHub's heading anchors, so links work in both places. */
export function slugify(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-')
}

function plain(token: Token | undefined): string {
  return (token?.children ?? [])
    .map((t) => (t.type === 'softbreak' || t.type === 'hardbreak' ? ' ' : t.content))
    .join('')
}

const md = new MarkdownIt({ html: false, linkify: true, typographer: false }).use(footnotes)

/** Tag blocks with their source line, give headings ids, and lift their marks out of the text. */
md.core.ruler.push('hub', (state) => {
  const seen = new Map<string, number>()
  state.tokens.forEach((token, i) => {
    // "← Parent page" lines help on GitHub. Here, the sidebar already does that job.
    if (token.type === 'paragraph_open' && plain(state.tokens[i + 1]).startsWith('←'))
      token.attrJoin('class', 'back')
    if (token.map && token.nesting === 1) token.attrSet('data-line', String(token.map[0] + 1))
    // Boxes that open with these words are asides about how something is built.
    if (token.type === 'blockquote_open' && /^Under the hood\b/.test(plain(state.tokens[i + 2])))
      token.attrJoin('class', 'hood')
    if (token.type !== 'heading_open') return
    const inline = state.tokens[i + 1]
    const full = plain(inline)
    const base = slugify(full)
    const count = seen.get(base) ?? 0
    seen.set(base, count + 1)
    token.attrSet('id', count ? `${base}-${count}` : base)

    const found = MARK.exec(full)
    const last = inline?.children?.at(-1)
    const kind = found?.[2]?.toLowerCase() as Mark | undefined
    if (found?.[1] && kind && last?.type === 'text') {
      last.content = last.content.replace(MARK, '')
      token.meta = { mark: kind, label: found[1] }
    } else if (/^open( questions)?$/i.test(full)) {
      token.meta = { mark: 'open', label: null }
    }
    const close = state.tokens[i + 2]
    if (close) close.meta = token.meta
  })
})

/** Each entry under a last "## Appendix" starts closed, so logs and details don't get in the way. */
md.core.ruler.push('appendix', (state) => {
  const start = state.tokens.findIndex(
    (t, i) =>
      t.type === 'heading_open' && t.tag === 'h2' && /^Appendix$/i.test(plain(state.tokens[i + 1]))
  )
  if (start < 0) return
  const out: Token[] = []
  let inside = true
  let entry = false
  const add = (type: string, tag: string, nesting: 1 | -1) => {
    const token = new state.Token(type, tag, nesting)
    token.block = true
    out.push(token)
  }
  const finish = () => {
    if (entry) add('entry_close', 'details', -1)
    entry = false
  }
  state.tokens.forEach((token, i) => {
    const heading = token.type === 'heading_open'
    if (token.type === 'footnote_block_open' || (heading && token.tag === 'h2' && i !== start)) {
      if (i > start) {
        finish()
        inside = false
      }
    }
    const opens = i > start && inside && heading && token.tag === 'h3'
    if (opens) {
      finish()
      add('entry_open', 'details', 1)
      add('summary_open', 'summary', 1)
      entry = true
    }
    out.push(token)
    if (i > start && inside && token.type === 'heading_close' && token.tag === 'h3')
      add('summary_close', 'summary', -1)
  })
  finish()
  state.tokens = out
})

const esc = (s: string) => md.utils.escapeHtml(s)

// The address bar holds the page, so a note's link has to name the page too.
const noteLink = (env: unknown, at: string) => `#/${esc((env as Env).path)}?at=${at}`
const noteNumber = (token: Token | undefined) => Number(token?.meta?.id ?? 0) + 1
const noteRef = (token: Token | undefined) => {
  const again = Number(token?.meta?.subId ?? 0)
  return `fnref${noteNumber(token)}${again ? `-${again}` : ''}`
}
md.renderer.rules.footnote_ref = (tokens, i, _options, env) => {
  const n = noteNumber(tokens[i])
  return `<sup class="note-ref" data-skip><a id="${noteRef(tokens[i])}" href="${noteLink(env, `fn${n}`)}" aria-label="Note ${n}">${n}</a></sup>`
}
md.renderer.rules.footnote_block_open = () =>
  '<section class="notes" aria-label="Notes"><h2 data-skip>Notes</h2>\n<ol>\n'
md.renderer.rules.footnote_open = (tokens, i) => `<li id="fn${noteNumber(tokens[i])}">`
md.renderer.rules.footnote_anchor = (tokens, i, _options, env) =>
  ` <a class="note-back" data-skip href="${noteLink(env, noteRef(tokens[i]))}">Back</a>`

md.renderer.rules.heading_close = (tokens, i) => {
  const token = tokens[i]
  const meta = token?.meta as { mark: Mark; label: string | null } | null
  const label = meta?.label
  const chip = label
    ? `<span class="mark mark-${meta.mark}" data-skip>${esc(label[0]?.toUpperCase() + label.slice(1))}</span>`
    : ''
  const agree =
    meta?.mark === 'proposed'
      ? '<button type="button" class="head-act" data-skip data-act="agree">Agree</button>'
      : ''
  const comment =
    token?.tag === 'h1'
      ? ''
      : '<button type="button" class="head-act" data-skip data-act="comment">Comment</button>'
  return `${chip}${agree}${comment}</${token?.tag}>\n`
}

md.renderer.rules.table_open = (tokens, i, options, _env, self) =>
  `<div class="table">${self.renderToken(tokens, i, options)}`
md.renderer.rules.table_close = () => '</table></div>\n'

const fence = md.renderer.rules.fence
md.renderer.rules.fence = (tokens, i, options, env, self) => {
  const token = tokens[i]
  if (token?.info.trim() !== 'mermaid') return fence?.(tokens, i, options, env, self) ?? ''
  const page = env as unknown as Env
  page.diagrams = (page.diagrams ?? 0) + 1
  return `<div class="figure" data-line="${(token.map?.[0] ?? 0) + 1}" data-figure="diagram-${page.diagrams}"><div class="plate" data-skip data-mermaid="${esc(token.content)}"></div></div>\n`
}

md.renderer.rules.image = (tokens, i, _options, env) => {
  const token = tokens[i]
  const src = String(token?.attrGet('src') ?? '')
  const alt = token?.content ?? ''
  const page = env as unknown as Env
  const file = path.posix.join(path.posix.dirname(page.path), src)
  // A sound is written like a picture, and becomes a button that plays it.
  if (/\.(wav|ogg|mp3)$/.test(src))
    return `<button type="button" class="sound" data-sound="/files/${esc(file)}">${esc(alt)}</button>`
  // So is a video, and it becomes a player.
  if (/\.(mp4|webm)$/.test(src))
    return `<span class="figure" data-figure="${esc(file)}"><span class="plate"><video src="/files/${esc(file)}?v=${page.version}" aria-label="${esc(alt)}" controls loop muted playsinline preload="metadata"></video></span><span class="caption">${esc(alt)}</span></span>`
  return `<span class="figure" data-figure="${esc(file)}"><span class="plate"><img src="/files/${esc(file)}?v=${page.version}" alt="${esc(alt)}" draggable="false"></span><span class="caption">${esc(alt)}</span></span>`
}

md.renderer.rules.link_open = (tokens, i, options, env, self) => {
  const token = tokens[i]
  const href = String(token?.attrGet('href') ?? '')
  if (/^[a-z]+:/i.test(href)) {
    token?.attrSet('target', '_blank')
    token?.attrSet('rel', 'noreferrer')
  } else {
    const page = env as unknown as Env
    const [file = '', at] = href.split('#')
    const target = file ? path.posix.join(path.posix.dirname(page.path), file) : page.path
    const linked = target.endsWith('/') ? firstPageIn(target) : target
    if (token && linked?.endsWith('.md') && !linked.startsWith('../'))
      token.attrSet('href', `#/${linked}${at ? `?at=${at}` : ''}`)
    // Code and other files are not shown here, so this only says which one it is.
    else if (token) token.attrs = [['title', `Not one of these pages: ${target}`]]
  }
  return self.renderToken(tokens, i, options)
}

/** A link to a folder opens its README, or else its first page. */
function firstPageIn(folder: string): string | undefined {
  const full = insideDocs(folder)
  if (!full || !fs.existsSync(full)) return undefined
  const names = fs.readdirSync(full).filter((name) => name.endsWith('.md'))
  const name = names.includes('README.md') ? 'README.md' : names.sort()[0]
  return name && folder + name
}

/** The folder decides the group, and pages directly in the docs folder have none. */
const group = (docPath: string) => (docPath.includes('/') ? docPath.slice(0, docPath.indexOf('/')) : '')

/** A fingerprint per block, so a reader can be shown which ones changed. */
function blocks(tokens: Token[]): Record<number, string> {
  const found: Record<number, string> = {}
  tokens.forEach((token, i) => {
    if (!token.map) return
    const line = token.map[0] + 1
    if (token.type === 'inline' || token.type === 'fence') found[line] = hash(token.content)
    if (token.type === 'tr_open') {
      const end = tokens.findIndex((t, j) => j > i && t.type === 'tr_close')
      found[line] = hash(
        tokens
          .slice(i, end)
          .map((t) => t.content)
          .join('|')
      )
    }
  })
  return found
}

/** Read what a page says about itself: its sections, their marks, and its open questions. */
export function outline(docPath: string, source: string): Omit<DocSummary, 'version'> {
  const tokens = md.parse(source, { path: docPath, version: '' })
  const sections: Section[] = []
  const questions: Question[] = []
  let title = path.basename(docPath, '.md')
  let listing = false
  let depth = 0

  tokens.forEach((token, i) => {
    const line = (token.map?.[0] ?? 0) + 1
    if (token.type === 'heading_open') {
      const text = plain(tokens[i + 1])
      const level = Number(token.tag.slice(1))
      const meta = token.meta as { mark: Mark; label: string | null } | null
      const mark = meta?.mark ?? null
      if (level === 1) title = text
      else sections.push({ id: String(token.attrGet('id')), title: text, level, mark, line })
      listing = mark === 'open' && !meta?.label
      if (mark === 'open' && meta?.label)
        questions.push({ doc: docPath, line, text })
    }
    if (token.type === 'list_item_open') {
      depth++
      if (listing && depth === 1)
        questions.push({ doc: docPath, line, text: plain(tokens[i + 2]) })
    }
    if (token.type === 'list_item_close') depth--
    if (token.type === 'inline') {
      const text = plain(token)
      const strong = token.children?.[0]?.type === 'text' ? token.children[2] : token.children?.[1]
      if (sections.length === 0 && strong && PAGE_MARK.test(strong.content))
        sections.push({
          id: '',
          title,
          level: 1,
          mark: strong.content.split(/[ .]/)[0]?.toLowerCase() as Mark,
          line,
        })
      const asked = /(?:^|\s)Open: (.+)$/.exec(text)
      if (!listing && asked?.[1] && token.content.includes('**Open:**'))
        questions.push({ doc: docPath, line, text: asked[1] })
    }
  })

  return {
    path: docPath,
    title,
    group: group(docPath),
    blocks: blocks(tokens),
    sections,
    questions,
  }
}

/** A page's words with the formatting removed, as they read on screen. */
export function plainText(source: string): string {
  return md
    .parse(source, { path: '', version: '' })
    .filter((t) => t.type === 'inline' || t.type === 'fence')
    .map((t) => (t.type === 'inline' ? plain(t) : t.content))
    .join(' ')
    .replace(/\s+/g, ' ')
}

const hash = (s: string) => createHash('sha1').update(s).digest('hex').slice(0, 12)

function walk(dir: string, prefix = ''): string[] {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (entry.name.startsWith('.')) return []
    if (entry.isDirectory()) return walk(path.join(dir, entry.name), `${prefix}${entry.name}/`)
    return entry.name.endsWith('.md') ? [prefix + entry.name] : []
  })
}

export function readSource(docPath: string): string | null {
  const full = insideDocs(docPath)
  return full && docPath.endsWith('.md') && fs.existsSync(full)
    ? fs.readFileSync(full, 'utf8')
    : null
}

/** The pages that a folder's own README.md links to, in that order. */
function linkedFrom(folder: string): string[] {
  const source = readSource(`${folder}README.md`) ?? ''
  // A link to a part of a page says nothing about the order, so those don't count.
  const links = [...source.matchAll(/\]\(([^)#\s:]+\.md)\)/g)]
  return links.map((m) => path.posix.join(folder, m[1] ?? ''))
}

/** Every page: those directly in the docs folder first, and then folder by folder. */
export function listDocs(): DocSummary[] {
  const all = walk(DOCS)
  const folders = [...new Set(all.map(group))].filter(Boolean)
  const linked = ['', ...folders.map((folder) => `${folder}/`)].flatMap(linkedFrom)
  const place = (list: string[], one: string) => {
    const at = list.indexOf(one)
    return at >= 0 ? at : list.length
  }
  const groups = ['', ...linked.map(group), ...folders]
  const first = new Set(['README.md', ...folders.map((folder) => `${folder}/README.md`)])
  const rank = (p: string) => (first.has(p) ? -1 : place(linked, p))
  return all
    .sort(
      (a, b) =>
        groups.indexOf(group(a)) - groups.indexOf(group(b)) ||
        rank(a) - rank(b) ||
        a.localeCompare(b)
    )
    .map((p) => {
      const source = readSource(p) ?? ''
      return { ...outline(p, source), version: hash(source) }
    })
}

function git(...args: string[]): string {
  try {
    return execFileSync('git', args, {
      cwd: DOCS,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim()
  } catch {
    return ''
  }
}

/** The commit's date once a page is committed, and the file's own date while it has new changes. */
function updatedAt(file: string): string {
  const saved = git('status', '--porcelain', '--', file)
    ? ''
    : git('log', '-1', '--format=%aI', '--', file)
  return saved || fs.statSync(file).mtime.toISOString()
}

export function renderDoc(docPath: string): RenderedDoc | null {
  const source = readSource(docPath)
  if (source === null) return null
  return {
    ...outline(docPath, source),
    updated: updatedAt(insideDocs(docPath) ?? ''),
    version: hash(source),
    html: md.render(source, { path: docPath, version: String(Date.now()) }),
  }
}
