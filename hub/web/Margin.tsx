import { useLayoutEffect, useRef, useState } from 'react'
import type { Anchor, Thread } from '../shared/types.ts'
import { DRAFT, type Tops } from './Article.tsx'
import { stack } from './layout.ts'
import { Composer, ThreadCard } from './ThreadCard.tsx'

interface Props {
  doc: string
  threads: Thread[]
  active: string | null
  draft: Anchor | null
  tops: Tops
  onActivate: (id: string) => void
  onSend: (text: string) => Promise<void>
  onCancel: () => void
  onReply: (id: string, text: string) => Promise<void>
  onResolve: (id: string) => void
  onReopen: (id: string) => void
  onRemove: (id: string) => void
}

export function Margin(props: Props) {
  const { threads, active, draft, tops } = props
  const ref = useRef<HTMLDivElement>(null)
  const [heights, setHeights] = useState<Record<string, number>>({})
  const shown = threads.filter((t) => t.state !== 'resolved' || t.id === active)
  const ids = [...shown.map((t) => t.id), ...(draft ? [DRAFT] : [])].join()

  // `ids` says when there are different cards to measure
  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    const cards = [...root.querySelectorAll<HTMLElement>('[data-card]')]
    const measure = () =>
      setHeights(Object.fromEntries(cards.map((c) => [c.dataset.card, c.offsetHeight])))
    measure()
    const observer = new ResizeObserver(measure)
    for (const card of cards) observer.observe(card)
    return () => observer.disconnect()
  }, [ids])

  const places = stack(
    [...shown.map((t) => t.id), ...(draft ? [DRAFT] : [])].map((id) => ({
      id,
      want: tops[id]?.top ?? 0,
      height: heights[id] ?? 80,
    })),
    draft ? DRAFT : active
  )
  const at = (id: string) => ({ '--top': `${places.get(id) ?? 0}px` }) as React.CSSProperties
  const bottom = Math.max(0, ...[...places].map(([id, top]) => top + (heights[id] ?? 80)))

  return (
    <aside className="margin" ref={ref} aria-label="Comments" style={{ minHeight: bottom + 40 }}>
      {!shown.length && !draft && (
        <p className="hint">
          Select any text to comment on it, or click a spot on a diagram. On a proposed section,
          point at its heading to agree in one click.
        </p>
      )}
      {shown.map((t) => (
        <div
          key={t.id}
          data-card={t.id}
          className={`slot${t.id === active && !draft ? ' front' : ''}`}
          style={at(t.id)}
        >
          <ThreadCard
            thread={t}
            active={t.id === active}
            lost={tops[t.id]?.lost ?? false}
            onActivate={() => props.onActivate(t.id)}
            onReply={(text) => props.onReply(t.id, text)}
            onResolve={() => props.onResolve(t.id)}
            onReopen={() => props.onReopen(t.id)}
            onRemove={() => props.onRemove(t.id)}
          />
        </div>
      ))}
      {draft && (
        <div data-card={DRAFT} className="slot slot-draft front" style={at(DRAFT)}>
          <section className="card card-draft active" aria-label="New comment">
            <Composer
              key={JSON.stringify(draft)}
              name={`${props.doc}:${JSON.stringify(draft)}`}
              autoFocus
              action="Comment"
              placeholder="Say what you think"
              onSend={props.onSend}
              onCancel={props.onCancel}
            />
          </section>
        </div>
      )}
    </aside>
  )
}
