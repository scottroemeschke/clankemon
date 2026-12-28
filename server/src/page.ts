// The numbers for everybody, without a script. Every value on it is from our own list, see messages.ts.

import type { Numbers } from './sums.ts'

const NAMES: [what: string, title: string][] = [
  ['messages', 'What arrived'],
  ['system', 'System'],
  ['agents', 'Agents that worked'],
  ['ai', 'AI model'],
  ['version', 'Version'],
  ['build', 'Download, or built from source'],
  ['connected', 'Had an agent after the first start'],
  ['eggs', 'Eggs that hatched'],
  ['started_in', 'Since when they have it'],
  ['ended_badly', 'It ended without a goodbye'],
  ['crashes', 'Crashes, by version']
]

const STYLE = `
:root { color-scheme: light dark; font: 16px/1.5 system-ui, sans-serif }
body { max-width: 44rem; margin: 3rem auto; padding: 0 1.25rem }
h1 { font-size: 1.75rem; line-height: 1.2 } h2 { margin-top: 2.5rem; font-size: 1.25rem }
table { border-collapse: collapse; width: 100% } caption, th { text-align: left; font-weight: 600 }
caption { padding-top: 1rem } td { padding: .2rem 0; border-top: 1px solid #8884 }
td + td { text-align: right; font-variant-numeric: tabular-nums }`

const safe = (text: string) => text.replace(/[&<>"]/g, (sign) => `&#${sign.charCodeAt(0)};`)

export function page({ weeks }: Numbers): string {
  const parts = Object.entries(weeks).map(([week, all]) => {
    const people = (all.messages?.started ?? 0) + (all.messages?.week ?? 0)
    const tables = NAMES.filter(([what]) => all[what]).map(([what, title]) => {
      const rows = Object.entries(all[what] ?? {}).map(([value, count]) => `<tr><td>${safe(value)}<td>${count}`)
      return `<table><caption>${title}</caption>${rows.join('')}</table>`
    })
    const open = `<details><summary>More about this week</summary>${tables.join('')}</details>`
    return `<h2>${safe(week)}</h2><p><b>${people}</b> ${people === 1 ? 'person' : 'people'} used it.</p>${open}`
  })
  return `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Clankemon in numbers</title><style>${STYLE}</style>
<h1>Clankemon in numbers</h1>
<p>These are only the people who said yes, so there are more. We don’t know who they are.
The same as data: <a href="/numbers">/numbers</a></p>
${parts.join('\n') || '<p>There’s nothing yet.</p>'}</html>`
}
