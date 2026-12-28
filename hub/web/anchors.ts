import type { Anchor } from '../shared/types.ts'

// Comments are tied to words, not positions, so they survive edits elsewhere on the page.
// The words either side are kept to tell apart phrases that appear more than once.

const CONTEXT = 40

/** Collapse whitespace, remembering where each kept character came from. */
export function squash(text: string): { text: string; from: number[] } {
  let out = ''
  const from: number[] = []
  let gap = true
  for (let i = 0; i < text.length; i++) {
    const c = text[i] ?? ''
    if (/\s/.test(c)) {
      if (!gap) {
        out += ' '
        from.push(i)
      }
      gap = true
    } else {
      out += c
      from.push(i)
      gap = false
    }
  }
  return { text: out, from }
}

const tidy = (s: string) => s.replace(/\s+/g, ' ').trim()

function sharedEnd(a: string, b: string): number {
  let n = 0
  while (n < a.length && n < b.length && a.at(-1 - n) === b.at(-1 - n)) n++
  return n
}

function sharedStart(a: string, b: string): number {
  let n = 0
  while (n < a.length && n < b.length && a[n] === b[n]) n++
  return n
}

/** Find a quote in the page. Null means those words are no longer there. */
export function locate(
  text: string,
  anchor: { quote: string; prefix?: string; suffix?: string }
): { start: number; end: number } | null {
  const page = squash(text)
  const quote = tidy(anchor.quote)
  if (!quote) return null
  const prefix = squash(anchor.prefix ?? '').text
  const suffix = squash(anchor.suffix ?? '').text
  let best: { at: number; score: number } | null = null
  for (let at = page.text.indexOf(quote); at >= 0; at = page.text.indexOf(quote, at + 1)) {
    const score =
      sharedEnd(page.text.slice(0, at).trimEnd(), prefix.trimEnd()) +
      sharedStart(page.text.slice(at + quote.length).trimStart(), suffix.trimStart())
    if (!best || score > best.score) best = { at, score }
  }
  if (!best) return null
  const start = page.from[best.at] ?? 0
  const end = (page.from[best.at + quote.length - 1] ?? start) + 1
  return { start, end }
}

export interface TextIndex {
  text: string
  nodes: { node: Text; start: number }[]
}

/** The page's own words in order, leaving out buttons, labels and diagrams. */
export function indexText(root: HTMLElement): TextIndex {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
    acceptNode: (node) =>
      node instanceof HTMLElement && node.hasAttribute('data-skip')
        ? NodeFilter.FILTER_REJECT
        : node instanceof Text
          ? NodeFilter.FILTER_ACCEPT
          : NodeFilter.FILTER_SKIP,
  })
  let text = ''
  const nodes: TextIndex['nodes'] = []
  while (walker.nextNode()) {
    const node = walker.currentNode as Text
    nodes.push({ node, start: text.length })
    text += node.data
  }
  return { text, nodes }
}

export function toRange(index: TextIndex, start: number, end: number): Range | null {
  const holding = (offset: number) => index.nodes.findLast((n) => n.start <= offset)
  const first = holding(start)
  const last = holding(end - 1)
  if (!first || !last) return null
  const range = document.createRange()
  range.setStart(first.node, start - first.start)
  range.setEnd(last.node, end - last.start)
  return range
}

/** The closed appendix entry something is in, if it can't be seen right now. */
export function closedEntry(node: Node): HTMLDetailsElement | null {
  const element = node instanceof Element ? node : node.parentElement
  if (element?.closest('summary')) return null
  return element?.closest<HTMLDetailsElement>('details:not([open])') ?? null
}

/** The heading a point on the page sits under. */
export function headingAbove(root: HTMLElement, node: Node): string | undefined {
  const headings = [...root.querySelectorAll<HTMLElement>('h1, h2, h3, h4')]
  const above = headings.findLast(
    (h) => h.contains(node) || h.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING
  )
  return above?.id || undefined
}

export function anchorFromRange(root: HTMLElement, range: Range): Anchor | null {
  const index = indexText(root)
  let start = -1
  let end = -1
  for (const { node, start: at } of index.nodes) {
    if (!range.intersectsNode(node)) continue
    const from = node === range.startContainer ? range.startOffset : 0
    const to = node === range.endContainer ? range.endOffset : node.length
    if (to <= from) continue
    if (start < 0) start = at + from
    end = at + to
  }
  if (start < 0) return null
  const quote = index.text.slice(start, end)
  if (!quote.trim()) return null
  return {
    kind: 'text',
    quote: quote.trim(),
    prefix: index.text.slice(Math.max(0, start - CONTEXT), start),
    suffix: index.text.slice(end, end + CONTEXT),
    heading: headingAbove(root, range.startContainer),
  }
}

export function anchorFromElement(root: HTMLElement, element: Element): Anchor | null {
  const range = document.createRange()
  range.selectNodeContents(element)
  return anchorFromRange(root, range)
}
