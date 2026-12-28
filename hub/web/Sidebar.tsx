import type { DocSummary, HubState, Mark } from '../shared/types.ts'
import { hrefFor, type ListName, type Lists } from './queue.ts'
import { hasChanged } from './seen.ts'

const LISTS: [ListName, string][] = [
  ['you', 'Needs you'],
  ['questions', 'Open questions'],
  ['agent', 'With the agent'],
  ['resolved', 'Resolved'],
]

const PRESENCE = {
  listening: 'The agent is here, and gets what you write',
  working: 'The agent is working on the comments',
  away: 'No agent is here. Comments will wait.',
}

const count = (docs: DocSummary[], mark: Mark) =>
  docs.flatMap((d) => d.sections).filter((s) => s.mark === mark).length

function tally(docs: DocSummary[]): string {
  return (['proposed', 'open'] as const).map((mark) => `${count(docs, mark)} ${mark}`).join(', ')
}

/** One segment per section still to settle, in page order. A settled page shows nothing. */
function Strip({ doc }: { doc: DocSummary }) {
  const marked = doc.sections.filter((s) => s.mark)
  if (!marked.length) return null
  return (
    <span className="strip" role="img" aria-label={tally([doc])} title={tally([doc])}>
      {marked.map((s) => (
        <i key={`${s.line}`} className={`seg-${s.mark}`} />
      ))}
    </span>
  )
}

export function Sidebar(props: {
  state: HubState
  lists: Lists
  path: string
  list: ListName | null
}) {
  const { docs, threads, presence } = props.state
  const groups = [...new Set(docs.map((d) => d.group))]

  const link = (d: DocSummary) => {
    const live = threads.filter((t) => t.doc === d.path && t.state !== 'resolved')
    const yours = live.filter((t) => t.state === 'you').length
    return (
      <a
        key={d.path}
        href={hrefFor.doc(d.path)}
        className="doc"
        aria-current={d.path === props.path ? 'page' : undefined}
      >
        <span className="name">
          {d.title}
          {hasChanged(d) && <i className="dot" role="img" aria-label="Changed" title="Changed" />}
        </span>
        {live.length > 0 && <span className={yours ? 'count yours' : 'count'}>{live.length}</span>}
        <Strip doc={d} />
      </a>
    )
  }

  return (
    <nav className="sidebar" aria-label="Pages">
      <div className="lists">
        {LISTS.map(([name, label]) => (
          <a
            key={name}
            href={hrefFor.list(name)}
            aria-current={props.list === name ? 'page' : undefined}
          >
            {label}
            <span className={name === 'you' && props.lists.you.length ? 'count yours' : 'count'}>
              {props.lists[name].length}
            </span>
          </a>
        ))}
      </div>
      {groups.map((group) => {
        const pages = docs.filter((d) => d.group === group)
        const marks = (['proposed', 'open'] as const).filter((mark) => count(pages, mark))
        return (
          <section key={group}>
            {group && <h2>{group[0]?.toUpperCase() + group.slice(1).replaceAll('-', ' ')}</h2>}
            {marks.length > 0 && (
              <p className="tally">
                {marks.map((mark) => (
                  <span key={mark}>
                    <i className={`seg-${mark}`} />
                    {count(pages, mark)} {mark}
                  </span>
                ))}
              </p>
            )}
            {pages.map(link)}
          </section>
        )
      })}
      <p className={`presence presence-${presence}`}>{PRESENCE[presence]}</p>
    </nav>
  )
}
