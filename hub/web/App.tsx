import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Anchor, HubState, RenderedDoc } from '../shared/types.ts'
import { Article, type Tops } from './Article.tsx'
import { anchorFromElement } from './anchors.ts'
import { api, GONE } from './api.ts'
import { ListPage } from './ListPage.tsx'
import { Margin } from './Margin.tsx'
import { buildLists, hrefFor, type ListName, stops } from './queue.ts'
import { Sidebar } from './Sidebar.tsx'
import { changedLines, markRead, startFrom } from './seen.ts'

const showMoment = (at: string) =>
  new Date(at).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' })

function readRoute() {
  const [path = '', query = ''] = location.hash.replace(/^#\/?/, '').split('?')
  const params = new URLSearchParams(query)
  const list = /^list\/(you|questions|agent|resolved)$/.exec(path)?.[1] as ListName | undefined
  return {
    hash: location.hash,
    list: list ?? null,
    path: list ? '' : decodeURIComponent(path),
    thread: params.get('thread'),
    line: params.get('line'),
    at: params.get('at'),
  }
}

/** Settling a section changes its id, and links to it should survive that. */
const withoutMark = (id: string) => id.replace(/-(proposed|open)(-.*)?$/, '')
const findHeading = (page: Element, id: string) =>
  document.getElementById(id) ??
  [...page.querySelectorAll('h2[id], h3[id]')].find((h) => withoutMark(h.id) === withoutMark(id))

export function App() {
  const [state, setState] = useState<HubState | null>(null)
  const [doc, setDoc] = useState<RenderedDoc | null>(null)
  const [place, setRoute] = useState(readRoute)
  const [active, setActive] = useState<string | null>(place.thread)
  const [draft, setDraft] = useState<Anchor | null>(null)
  const [tops, setTops] = useState<Tops>({})
  const [error, setError] = useState<string | null>(null)
  const [menu, setMenu] = useState(false)
  const [reads, setReads] = useState(0)
  const root = useRef<HTMLElement | null>(null)
  const arrived = useRef('')
  /** The page that has finished drawing, diagrams included. */
  const drawn = useRef('')

  /** Run something that can fail, and say so if it does. */
  const attempt = useCallback(async <T,>(work: Promise<T>): Promise<T> => {
    try {
      const value = await work
      setError(null)
      return value
    } catch (e) {
      setError((e as Error).message)
      throw e
    }
  }, [])

  const latest = useRef(0)
  const refresh = useCallback(async () => {
    const turn = ++latest.current
    const next = await attempt(api.state()).catch(() => null)
    // Two updates can come back out of order. Only the newest counts.
    if (!next || turn !== latest.current) return
    startFrom(next.docs)
    setState(next)
  }, [attempt])

  useEffect(() => {
    refresh()
    const events = new EventSource('/api/events')
    events.onmessage = refresh
    events.onopen = refresh
    events.onerror = () => setError(GONE)
    const onHash = () => {
      setRoute(readRoute())
      setMenu(false)
    }
    addEventListener('hashchange', onHash)
    return () => {
      events.close()
      removeEventListener('hashchange', onHash)
    }
  }, [refresh])

  const start = state?.docs[0]?.path ?? ''
  // Without a page in the address, it's the first one.
  const route = useMemo(
    () => (place.list || place.path ? place : { ...place, path: start }),
    [place, start]
  )
  const summary = state?.docs.find((d) => d.path === route.path)
  const version = summary?.version

  // `version` is what says the page needs reading again
  useEffect(() => {
    if (!route.path) return
    let current = true
    attempt(api.doc(route.path))
      .then((d) => current && setDoc(d))
      .catch(() => current && setDoc(null))
    return () => {
      current = false
    }
  }, [route.path, version, attempt])

  useEffect(() => {
    document.title = summary ? `${summary.title}, Docs hub` : 'Docs hub'
  }, [summary])

  /** Go to whatever the link pointed at, once per link, after the page is drawn. */
  const arrive = useCallback(() => {
    const page = root.current
    // Diagrams change the height of a page, so wait until this one has finished drawing.
    if (!page || drawn.current !== route.path || arrived.current === route.hash) return
    arrived.current = route.hash
    setDraft(null)
    setActive(route.thread)
    if (route.thread) return
    const target = route.line
      ? [...page.querySelectorAll(`[data-line="${CSS.escape(route.line)}"]`)].at(-1)
      : route.at
        ? findHeading(page, decodeURIComponent(route.at))
        : null
    if (!target) {
      scrollTo(0, 0)
      return
    }
    const entry = target.closest('details')
    if (entry) entry.open = true
    const middle = route.line || /^fn/.test(target.id)
    target.scrollIntoView({ block: middle ? 'center' : 'start' })
    if (route.line) setDraft(anchorFromElement(page, target))
  }, [route])

  const latestArrive = useRef(arrive)
  useEffect(() => {
    latestArrive.current = arrive
    arrive()
  }, [arrive])
  // Never changes, because a new one would make the article draw itself again.
  const onReady = useCallback((el: HTMLElement, path: string) => {
    root.current = el
    drawn.current = path
    latestArrive.current()
  }, [])

  // A followed link scrolls to its comment as soon as the comment has been placed.
  const shownThread = useRef('')
  useEffect(() => {
    const spot = active ? tops[active] : undefined
    if (!route.thread || route.thread !== active || !spot || shownThread.current === route.hash)
      return
    if (arrived.current !== route.hash) return
    shownThread.current = route.hash
    const top = root.current?.getBoundingClientRect().top ?? 0
    scrollTo({ top: scrollY + top + spot.top - innerHeight / 3 })
  }, [active, tops, route])

  const threads = useMemo(
    () => state?.threads.filter((t) => t.doc === route.path) ?? [],
    [state, route.path]
  )
  const lists = useMemo(() => state && buildLists(state), [state])
  // `reads` says the stored record changed
  const changed = useMemo(() => (summary ? changedLines(summary) : []), [summary, reads])

  const go = useCallback(
    (step: 1 | -1) => {
      if (!lists) return
      const all = stops(lists)
      if (!all.length) return
      const here = all.indexOf(active ? `#/${route.path}?thread=${active}` : location.hash)
      const onPage = all.findIndex((s) => s.startsWith(`#/${route.path}?`))
      const next =
        here >= 0
          ? (here + step + all.length) % all.length
          : onPage >= 0
            ? onPage
            : step > 0
              ? 0
              : all.length - 1
      location.hash = all[next] ?? ''
    },
    [lists, active, route.path]
  )

  const resolveThread = useCallback(
    async (id: string) => {
      await attempt(api.resolve(id)).catch(() => null)
      setActive(null)
      refresh()
    },
    [attempt, refresh]
  )

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        (e.target as HTMLElement).closest('textarea, input') ||
        e.metaKey ||
        e.ctrlKey ||
        e.altKey
      )
        return
      if (e.key === 'n') go(1)
      if (e.key === 'p') go(-1)
      if (e.key === 'Escape') {
        setActive(null)
        setDraft(null)
        setMenu(false)
      }
      const current = threads.find((t) => t.id === active)
      if (e.key === 'e' && current?.state === 'you') resolveThread(current.id)
      if (e.key === 'r' && current) {
        e.preventDefault()
        document.querySelector<HTMLTextAreaElement>('.card.active textarea')?.focus()
      }
    }
    addEventListener('keydown', onKey)
    return () => removeEventListener('keydown', onKey)
  }, [go, active, threads, resolveThread])

  const onComment = useCallback((anchor: Anchor) => {
    setActive(null)
    setDraft(anchor)
  }, [])
  const onActivate = useCallback((id: string | null) => {
    setDraft(null)
    setActive(id)
  }, [])
  const onAgree = useCallback(
    async (anchor: Anchor) => {
      const agreed = api.comment(route.path, anchor, 'Agreed. Mark this as settled.')
      await attempt(agreed).catch(() => null)
      refresh()
    },
    [route.path, attempt, refresh]
  )

  if (!state || !lists) return <p className="loading">{error ?? 'Reading the docs'}</p>

  const waiting = lists.you.length
  const unanswered = lists.questions.length

  return (
    <div className={menu ? 'app menu-open' : 'app'}>
      <Sidebar state={state} lists={lists} path={route.path} list={route.list} />
      <div className="desk">
        <header className="bar">
          <button
            type="button"
            className="menu"
            onClick={() => setMenu(!menu)}
            aria-expanded={menu}
          >
            Pages
          </button>
          <span className="left">
            {waiting
              ? `${waiting} ${waiting === 1 ? 'needs' : 'need'} you`
              : unanswered
                ? `${unanswered} open ${unanswered === 1 ? 'question' : 'questions'}`
                : 'All caught up'}
          </span>
          {waiting + unanswered > 0 && (
            <>
              <button type="button" onClick={() => go(-1)}>
                Previous <kbd>p</kbd>
              </button>
              <button type="button" className="primary" onClick={() => go(1)}>
                Next <kbd>n</kbd>
              </button>
            </>
          )}
        </header>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {route.list ? (
          <ListPage name={route.list} lists={lists} docs={state.docs} />
        ) : doc && doc.path === route.path ? (
          <main className="spread">
            <div className="sheet">
              <div className="tools">
                <p className="updated">
                  Updated <time dateTime={doc.updated}>{showMoment(doc.updated)}</time>
                </p>
                {changed.length > 0 && summary && (
                  <button
                    type="button"
                    onClick={() => {
                      markRead(summary)
                      setReads((n) => n + 1)
                    }}
                  >
                    Mark {changed.length} {changed.length === 1 ? 'change' : 'changes'} as read
                  </button>
                )}
                <button type="button" onClick={() => onComment({ kind: 'page' })}>
                  Comment on the page
                </button>
              </div>
              <Article
                doc={doc}
                threads={threads}
                active={active}
                draft={draft}
                changed={changed}
                onActivate={onActivate}
                onComment={onComment}
                onAgree={onAgree}
                onTops={setTops}
                onReady={onReady}
              />
            </div>
            <Margin
              doc={doc.path}
              threads={threads}
              active={active}
              draft={draft}
              tops={tops}
              onActivate={onActivate}
              onCancel={() => setDraft(null)}
              onSend={async (text) => {
                if (!draft) return
                const made = await attempt(api.comment(doc.path, draft, text))
                await refresh()
                setDraft(null)
                setActive(made.id)
              }}
              onReply={async (id, text) => {
                await attempt(api.reply(id, text))
                await refresh()
              }}
              onResolve={resolveThread}
              onReopen={async (id) => {
                await attempt(api.reopen(id)).catch(() => null)
                refresh()
              }}
              onRemove={async (id) => {
                await attempt(api.remove(id)).catch(() => null)
                setActive(null)
                refresh()
              }}
            />
          </main>
        ) : (
          <p className="loading">
            {summary ? 'Opening the page' : 'That page doesn’t exist. '}
            {!summary && <a href={hrefFor.doc(start)}>Go to the first page</a>}
          </p>
        )}
      </div>
    </div>
  )
}
