import mermaid from 'mermaid'
import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { Anchor, RenderedDoc, Thread } from '../shared/types.ts'
import {
  anchorFromElement,
  anchorFromRange,
  closedEntry,
  headingAbove,
  indexText,
  locate,
  toRange,
} from './anchors.ts'
import { type Bar, changeBars } from './layout.ts'
import { playSound } from './sound.ts'

mermaid.initialize({
  startOnLoad: false,
  theme: 'base',
  fontFamily: "'Schibsted Grotesk Variable', sans-serif",
  themeVariables: {
    fontSize: '15px',
    primaryColor: '#eaf2ef',
    primaryBorderColor: '#2f6a5c',
    primaryTextColor: '#14211d',
    secondaryColor: '#fff3c4',
    tertiaryColor: '#f6f8f7',
    lineColor: '#4d635c',
    edgeLabelBackground: '#ffffff',
  },
})

/** Where each comment's words are, measured from the top of the page. */
export type Tops = Record<string, { top: number; lost: boolean }>

export const DRAFT = 'draft'

interface Props {
  doc: RenderedDoc
  threads: Thread[]
  active: string | null
  draft: Anchor | null
  changed: number[]
  onActivate: (id: string | null) => void
  onComment: (anchor: Anchor) => void
  onAgree: (anchor: Anchor) => void
  onTops: (tops: Tops) => void
  onReady: (el: HTMLElement, path: string) => void
}

let diagramCount = 0

async function drawDiagrams(root: HTMLElement) {
  for (const plate of root.querySelectorAll<HTMLElement>('[data-mermaid]')) {
    try {
      const { svg } = await mermaid.render(`diagram-${++diagramCount}`, plate.dataset.mermaid ?? '')
      plate.innerHTML = svg
    } catch (error) {
      plate.textContent = `This diagram has a mistake in it: ${(error as Error).message}`
    }
  }
}

/** Until all pictures and videos have their height, so that the comments next to them don't move. */
const mediaLoaded = (root: HTMLElement) =>
  Promise.all([
    ...[...root.querySelectorAll('img')].map((img) =>
      img.complete
        ? null
        : new Promise((done) => {
            img.onload = img.onerror = done
          })
    ),
    ...[...root.querySelectorAll('video')].map((video) =>
      video.readyState > 0 || video.error
        ? null
        : new Promise((done) => {
            video.onloadedmetadata = video.onerror = done
          })
    ),
  ])

export const Article = memo(function Article(props: Props) {
  const { doc, threads, active, draft, changed, onTops, onReady } = props
  const ref = useRef<HTMLElement>(null)
  const ranges = useRef<{ id: string; range: Range }[]>([])
  const [ready, setReady] = useState(0)
  const [bars, setBars] = useState<Bar[]>([])
  const [selection, setSelection] = useState<{ anchor: Anchor; x: number; y: number } | null>(null)

  // React never touches the page's own markup, so highlights and diagrams stay put.
  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    let current = true
    root.innerHTML = doc.html
    setSelection(null)
    setReady((n) => n + 1)
    Promise.all([drawDiagrams(root), mediaLoaded(root), document.fonts.ready]).then(() => {
      if (!current) return
      setReady((n) => n + 1)
      onReady(root, doc.path)
    })
    return () => {
      current = false
    }
  }, [doc.html, doc.path, onReady])

  // `ready` reruns this once diagrams have been drawn
  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    const measure = () => {
      const origin = root.getBoundingClientRect().top
      const index = indexText(root)
      const tops: Tops = {}
      ranges.current = []
      for (const pin of root.querySelectorAll('.pin')) pin.remove()

      const place = (id: string, anchor: Anchor, look: string) => {
        const heading =
          anchor.kind !== 'page' && anchor.heading ? document.getElementById(anchor.heading) : null
        const fallback = heading ? heading.getBoundingClientRect().top - origin : 0
        if (anchor.kind === 'text') {
          const found = locate(index.text, anchor)
          const range = found && toRange(index, found.start, found.end)
          if (range) {
            const closed = closedEntry(range.startContainer)
            if (closed && id === active) closed.open = true
            else if (closed) {
              tops[id] = { top: closed.getBoundingClientRect().top - origin, lost: false }
              return
            }
            if (look) ranges.current.push({ id, range })
            tops[id] = { top: range.getBoundingClientRect().top - origin, lost: false }
            return
          }
        }
        if (anchor.kind === 'figure') {
          const plate = root.querySelector(`[data-figure="${CSS.escape(anchor.figure)}"] .plate`)
          if (plate) {
            const box = plate.getBoundingClientRect()
            tops[id] = { top: box.top - origin + (box.height * anchor.y) / 100, lost: false }
            if (!look) return
            const pin = document.createElement('button')
            pin.type = 'button'
            pin.className = `pin pin-${look}`
            pin.dataset.thread = id
            pin.setAttribute('aria-label', 'Show this comment')
            pin.style.left = `${anchor.x}%`
            pin.style.top = `${anchor.y}%`
            plate.append(pin)
            return
          }
        }
        tops[id] = { top: fallback, lost: anchor.kind !== 'page' }
      }

      for (const t of threads) {
        const look = t.id === active ? 'active' : t.state === 'resolved' ? '' : t.state
        place(t.id, t.anchor, look)
      }
      if (draft) place(DRAFT, draft, 'draft')

      for (const look of ['you', 'agent', 'active', 'draft']) {
        const matching = ranges.current.filter(({ id }) => {
          if (id === DRAFT) return look === 'draft'
          if (id === active) return look === 'active'
          return threads.find((t) => t.id === id)?.state === look
        })
        CSS.highlights.set(`hub-${look}`, new Highlight(...matching.map((r) => r.range)))
      }
      onTops(tops)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(root)
    return () => observer.disconnect()
  }, [threads, active, draft, ready, onTops])

  // `ready` means the markup was just replaced
  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    for (const button of root.querySelectorAll<HTMLButtonElement>('[data-act="agree"]')) {
      const heading = button.parentElement?.id
      const agreed = threads.some(
        (t) =>
          t.state !== 'resolved' &&
          t.anchor.kind === 'text' &&
          t.anchor.heading === heading &&
          t.messages[0]?.text.startsWith('Agreed')
      )
      button.disabled = agreed
      button.textContent = agreed ? 'Agreed' : 'Agree'
    }
  }, [threads, ready])

  // `ready` reruns this once pictures have their size
  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    const isChanged = new Set(changed)
    const measure = () => {
      const origin = root.getBoundingClientRect().top
      const blocks = Object.keys(doc.blocks).flatMap((line) => {
        const el = [...root.querySelectorAll<HTMLElement>(`[data-line="${line}"]`)].at(-1)
        // A code block carries its line on the code, not on the box around it. What's inside a closed
        // entry still has a position, far below the page, so the entry's own row stands in for it.
        const shown = el && (closedEntry(el) ?? el.closest('pre') ?? el)
        const box = shown?.getBoundingClientRect()
        if (!box?.height) return []
        const [top, bottom] = [box.top - origin, box.bottom - origin]
        return [{ top, bottom, changed: isChanged.has(Number(line)) }]
      })
      setBars(changeBars(blocks))
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(root)
    return () => observer.disconnect()
  }, [changed, doc.blocks, ready])

  useEffect(() => {
    const read = () => {
      const root = ref.current
      const chosen = getSelection()
      if (!root || !chosen || chosen.isCollapsed || !chosen.rangeCount) return setSelection(null)
      const range = chosen.getRangeAt(0)
      if (!root.contains(range.commonAncestorContainer)) return setSelection(null)
      const anchor = anchorFromRange(root, range)
      const box = range.getBoundingClientRect()
      const origin = root.getBoundingClientRect()
      if (anchor) setSelection({ anchor, x: box.right - origin.left, y: box.top - origin.top })
    }
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest('textarea, input')
      if (e.key === 'c' && !typing && !e.metaKey && !e.ctrlKey && !e.altKey && selection) {
        e.preventDefault()
        props.onComment(selection.anchor)
        getSelection()?.removeAllRanges()
      }
    }
    document.addEventListener('selectionchange', read)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('selectionchange', read)
      document.removeEventListener('keydown', onKey)
    }
  }, [selection, props.onComment])

  const onClick = (e: React.MouseEvent) => {
    const root = ref.current
    const target = e.target as HTMLElement
    if (!root) return
    const action = target.closest<HTMLElement>('[data-act]')
    if (action?.parentElement) {
      const anchor = anchorFromElement(root, action.parentElement)
      if (anchor) (action.dataset.act === 'agree' ? props.onAgree : props.onComment)(anchor)
      return
    }
    const pin = target.closest<HTMLElement>('.pin')
    if (pin) {
      if (pin.dataset.thread !== DRAFT) props.onActivate(pin.dataset.thread ?? null)
      return
    }
    if (target.closest('a, video')) return
    const sound = target.closest<HTMLElement>('.sound')
    if (sound) return playSound(sound)
    const plate = target.closest<HTMLElement>('.plate')
    if (plate) {
      const box = plate.getBoundingClientRect()
      props.onComment({
        kind: 'figure',
        figure: plate.closest<HTMLElement>('.figure')?.dataset.figure ?? '',
        x: ((e.clientX - box.left) / box.width) * 100,
        y: ((e.clientY - box.top) / box.height) * 100,
        heading: headingAbove(root, plate),
      })
      return
    }
    if (!getSelection()?.isCollapsed) return
    const hit = ranges.current.find(
      ({ id, range }) =>
        id !== DRAFT &&
        [...range.getClientRects()].some(
          (r) =>
            e.clientX >= r.left &&
            e.clientX <= r.right &&
            e.clientY >= r.top &&
            e.clientY <= r.bottom
        )
    )
    props.onActivate(hit?.id ?? null)
  }

  return (
    <div className="page">
      {/* every comment is also reachable from the margin and with n and p */}
      <article ref={ref} onClick={onClick} />
      {bars.map((bar) => (
        <i key={bar.top} className="bar-changed" style={bar} />
      ))}
      {selection && (
        <button
          type="button"
          className="select-act"
          style={{ left: Math.min(selection.x, 620), top: selection.y }}
          onMouseDown={(e) => e.preventDefault()}
          onPointerDown={(e) => {
            // A tap clears the selection before it becomes a click, so a finger acts right away.
            if (e.pointerType === 'mouse') return
            e.preventDefault()
            props.onComment(selection.anchor)
            getSelection()?.removeAllRanges()
          }}
          onClick={() => {
            props.onComment(selection.anchor)
            getSelection()?.removeAllRanges()
          }}
        >
          Comment
        </button>
      )}
    </div>
  )
})
