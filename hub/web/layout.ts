export interface Box {
  id: string
  /** Where the comment would sit if it had the margin to itself. */
  want: number
  height: number
}

const GAP = 10

/**
 * Stack margin comments beside their text without overlaps. The active one gets its exact
 * spot and the others move out of its way.
 */
export function stack(boxes: Box[], active: string | null): Map<string, number> {
  const sorted = [...boxes].sort((a, b) => a.want - b.want)
  const tops = new Map<string, number>()
  const pivot = Math.max(
    0,
    sorted.findIndex((b) => b.id === active)
  )
  let floor = Number.NEGATIVE_INFINITY
  for (const box of sorted.slice(pivot)) {
    const top = Math.max(box.want, floor)
    tops.set(box.id, top)
    floor = top + box.height + GAP
  }
  const first = sorted[pivot]
  let ceiling = first ? (tops.get(first.id) ?? 0) : 0
  for (const box of sorted.slice(0, pivot).reverse()) {
    const top = Math.min(box.want, ceiling - box.height - GAP)
    tops.set(box.id, top)
    ceiling = top
  }
  // Too many above the active one to fit: push everything down from the top of the page.
  let top = 0
  for (const box of sorted) {
    const at = Math.max(tops.get(box.id) ?? 0, top)
    tops.set(box.id, at)
    top = at + box.height + GAP
  }
  return tops
}

export interface Bar {
  top: number
  height: number
}

/** One straight bar beside each unbroken run of changed blocks, whatever their indent. */
export function changeBars(blocks: { top: number; bottom: number; changed: boolean }[]): Bar[] {
  const bars: Bar[] = []
  let run: { top: number; bottom: number } | null = null
  const close = () => {
    if (run) bars.push({ top: run.top, height: run.bottom - run.top })
    run = null
  }
  for (const { top, bottom, changed } of blocks) {
    if (!changed) close()
    else if (run) run.bottom = Math.max(run.bottom, bottom)
    else run = { top, bottom }
  }
  close()
  return bars
}
