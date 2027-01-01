// The dashboard with the numbers. It needs no script: the charts are plain boxes, what you point at says more, and the
// buttons at the top are links. Every name in the numbers is from our own list, see messages.ts. Only the reports have
// texts by other people, so those always go through `safe`.

import type { Report } from './reports.ts'
import type { Downloads, Numbers } from './sums.ts'
import { startOf, weekOf } from './week.ts'

const WEEK = 7 * 86_400_000
/** Only the maintainers can open it. */
const TRAFFIC = 'https://github.com/scottroemeschke/clankemon/graphs/traffic'
/** How many weeks you can look at. The last one is everything. */
const RANGES = [8, 12, 26, 0]
const DEFAULT = 12
/** How many weeks later we still look if somebody is there. */
const LATER = 8

type View = { now: number; fake: boolean; weeks: number }
type Row = { name: string; count: number }
type Week = { week: string; from: string; isOver: boolean; new: number; back: number; people: number; crashes: number; downloads?: number }

/** From the address: `/?fake&weeks=26`. */
export function viewOf(address: URL, now: number): View {
  const weeks = Number(address.searchParams.get('weeks') ?? DEFAULT)
  return { now, fake: address.searchParams.has('fake'), weeks: RANGES.includes(weeks) ? weeks : DEFAULT }
}

const safe = (text: string) => text.replace(/[&<>"]/g, (sign) => `&#${sign.charCodeAt(0)};`)
const sum = (rows: Record<string, number>) => Object.values(rows).reduce((a, b) => a + b, 0)
const whole = (count: number) => Math.round(count).toLocaleString('en-US')
const percent = (part: number, all: number) => (all > 0 ? `${Math.round((100 * part) / all)}%` : '–')
const plural = (count: number, one: string, more: string) => `${whole(count)} ${count === 1 ? one : more}`
const day = (ms: number) =>
  new Date(ms).toLocaleDateString('en-US', { month: 'short', day: 'numeric', timeZone: 'UTC' })

const NAMES: Record<string, string> = {
  'claude-code': 'Claude Code',
  codex: 'Codex',
  opencode: 'OpenCode',
  copilot: 'Copilot',
  antigravity: 'Antigravity',
  pi: 'Pi',
  'qwen-code': 'Qwen Code',
  openrouter: 'OpenRouter',
  local: 'On their computer',
  other: 'Another address',
  off: 'Off',
  windows: 'Windows',
  linux: 'Linux',
  mac: 'Mac',
  download: 'Downloaded',
  source: 'Built it themselves',
  '0': 'None',
  '1-2': '1 or 2',
  '3-5': '3 to 5',
  more: 'More'
}

function systemName(system: string): string {
  const [kind = '', more = ''] = system.split('-')
  if (kind === 'windows') return `Windows ${more}`
  if (kind === 'macos') return `macOS ${more}`
  if (kind !== 'linux') return 'Something else'
  const desktops: Record<string, string> = { gnome: 'GNOME', kde: 'KDE', xfce: 'Xfce', mate: 'MATE', cosmic: 'COSMIC' }
  return `Linux, ${desktops[more] ?? more.charAt(0).toUpperCase() + more.slice(1)}`
}

export function dashboard({ weeks: all, downloads }: Numbers, view: View): string {
  const current = weekOf(view.now)
  const known = [...Object.keys(all), ...Object.keys(downloads)].filter((week) => week <= current)
  const oldest = known.length > 0 ? startOf(known.reduce((a, b) => (a < b ? a : b))) : view.now
  const every: Week[] = []
  let until: number | undefined
  for (let at = oldest; at <= view.now; at += WEEK) {
    const week = weekOf(at)
    const { messages = {} } = all[week] ?? {}
    const [fresh, back] = [messages.started ?? 0, messages.week ?? 0]
    const crashes = messages.crash ?? 0
    // The first time, nobody knows in which week they were. A week without an answer from GitHub is in the next one.
    const now = downloads[week] ? sum(downloads[week]) : undefined
    const more = now !== undefined && until !== undefined ? Math.max(now - until, 0) : undefined
    until = now ?? until
    every.push({
      week,
      from: day(startOf(week)),
      isOver: week < current,
      new: fresh,
      back,
      people: fresh + back,
      crashes,
      downloads: more
    })
  }
  const shown = view.weeks > 0 ? every.slice(-view.weeks) : every
  const body = known.length === 0 ? nothing(view) : charts(all, every, shown, downloads[Object.keys(downloads).sort().at(-1) ?? ''] ?? {})
  const ranges = RANGES.map(
    (weeks) =>
      `<a href="${address(view, { weeks })}"${weeks === view.weeks ? ' aria-current="true"' : ''}>${weeks > 0 ? `${weeks} weeks` : 'All'}</a>`
  )
  const note = 'Only includes people who turned statistics on, so the real numbers are higher. Updated every hour.'
  return html(view, 'numbers', `<nav aria-label="How many weeks">${ranges.join('')}</nav>${body}`, note)
}

/** What people wrote. */
export function reportsPage(all: Report[], view: View): string {
  const list = (kind: Report['kind'], title: string) => {
    const some = all.filter((report) => report.kind === kind)
    const items = some.map(
      ({ day: at, version, build, system, text, details }) =>
        `<li class="card"><p class="when">${day(Date.parse(at))} · ${safe(version)}${build === 'source' ? ', built it themselves' : ''} · ${safe(systemName(system))}</p><p class="wrote">${safe(text)}</p>${details ? `<details><summary>The log</summary><pre tabindex="0">${safe(details)}</pre></details>` : ''}`
    )
    const body = items.length > 0 ? `<ul class="reports">${items.join('')}</ul>` : '<p class="card empty">Nothing yet.</p>'
    return `<section><h2>${title} <span>${some.length}</span></h2>${body}</section>`
  }
  const note = 'Written and sent in the program. Nobody can be answered, because it doesn’t ask who they are. Deleted after a year.'
  return html(view, 'reports', `<div class="both">${list('bug', 'Bug reports')}${list('wish', 'Feature requests')}</div>`, note)
}

function charts(all: Numbers['weeks'], every: Week[], shown: Week[], everGot: Downloads): string {
  // The week that still runs has only a part of its people. So the numbers are from the last whole one, if there is one.
  const last = every.filter((week) => week.isOver).at(-1) ?? every.at(-1)!
  const before = every[every.indexOf(last) - 1]
  const sums = all[last.week] ?? {}
  const started = shown.reduce((sum, week) => sum + week.new, 0)
  const over = (what: string, value: string) =>
    shown.reduce((sum, { week }) => sum + (all[week]?.[what]?.[value] ?? 0), 0)
  const hatched = over('messages', 'first-egg')
  const connected = over('connected', 'yes')
  const when = last.isOver ? `Week of ${last.from}` : 'This week so far'
  const stays = stayed(all, every, shown)
  const ranked = (what: string, name = (value: string) => NAMES[value] ?? value) =>
    Object.entries(sums[what] ?? {})
      .map(([value, count]) => ({ name: name(value), count }))
      .sort((a, b) => b.count - a.count)
  const eggs = ['0', '1-2', '3-5', 'more'].map((value) => ({ name: NAMES[value]!, count: sums.eggs?.[value] ?? 0 }))
  const perHundred = (week: Week) => (week.people > 0 ? (100 * week.crashes) / week.people : 0)
  // Only the weeks for which we know both.
  const both = shown.filter((week) => week.downloads !== undefined)
  const got = both.reduce((count, week) => count + week.downloads!, 0)
  const saidYes = both.reduce((count, week) => count + week.new, 0)
  const badly = sums.ended_badly?.yes ?? 0

  return `
<section class="top-row">
  <div class="card hero"><p class="label">People who used it</p>
    <p class="big">${whole(last.people)}</p>${change(last.people, before?.people, 'up')}<p class="when">${when}</p></div>
  ${tile('New people', whole(last.new), change(last.new, before?.new, 'up'), when)}
  ${tile('Still there after 4 weeks', stays.after(4), '', 'Of everybody who started in these weeks')}
  ${tile('Crashes per 100 people', perHundred(last).toFixed(1), before ? change(perHundred(last), perHundred(before), 'down') : '', when)}
  ${tile('Gone without a goodbye', percent(badly, last.back), '', `Of the ${plural(last.back, 'person', 'people')} who came back`)}
</section>
<section class="grid">
  ${card(
    'People each week',
    'Everybody counts once a week. The last week still runs.',
    columns(
      shown.map((week) => ({
        week,
        parts: [week.back, week.new],
        says: `<b>${plural(week.people, 'person', 'people')}</b><span class="key back">${whole(week.back)} came back</span><span class="key new">${whole(week.new)} new</span>`
      })),
      whole
    ),
    table(
      ['Week of', 'Came back', 'New', 'Together'],
      shown.map((week) => [week.from, whole(week.back), whole(week.new), whole(week.people)])
    ),
    '<p class="legend"><span class="key back">Came back</span><span class="key new">New</span></p>',
    'wide'
  )}
  ${card('Who stays', 'Of everybody who started in a week, how many were still there later.', stays.chart, '', '', 'wide')}
  ${card(
    'The first steps',
    'Everybody who started in these weeks.',
    bars(
      [
        { name: 'Turned statistics on', count: started },
        { name: 'Had an agent connected', count: connected },
        { name: 'Hatched the first egg', count: hatched }
      ],
      started
    )
  )}
  ${card('Agents', `${when}. Some people use more than one.`, bars(ranked('agents'), last.back))}
  ${card('Systems', when, bars(ranked('system', systemName), last.people))}
  ${card('AI model', when, bars(ranked('ai'), last.people))}
  ${card('Eggs each person hatched', when, bars(eggs, last.back))}
  ${card('Versions', when, bars(ranked('version', (version) => version), last.people))}
  ${card('Where they got it', when, bars(ranked('build'), last.people))}
  ${card(
    'Downloads by system',
    'All of them until now, from GitHub.',
    bars(
      Object.entries(everGot)
        .map(([system, count]) => ({ name: NAMES[system] ?? system, count }))
        .sort((a, b) => b.count - a.count),
      sum(everGot),
      'Downloads'
    )
  )}
  ${card(
    'Statistics turned on',
    'New people, for all downloads in these weeks.',
    bars(
      [
        { name: 'Downloads', count: got },
        { name: 'Turned statistics on', count: saidYes }
      ],
      got,
      'Number'
    ),
    `<p class="note">Only a hint: an update is a download too, and so is a robot. Whoever builds it or uses Nix isn’t one. <a href="${TRAFFIC}">Clones are at GitHub</a>, but most of them are our own checks.</p>`
  )}
  ${card(
    'Downloads each week',
    'From GitHub, also updates.',
    both.length === 0
      ? '<p class="empty">This needs two weeks.</p>'
      : columns(
          shown.map((week) => ({
            week,
            parts: [week.downloads ?? 0],
            says: `<b>${week.downloads === undefined ? 'Nobody knows' : plural(week.downloads, 'download', 'downloads')}</b><span>${plural(week.new, 'new person', 'new people')} with statistics on</span>`
          })),
          whole
        ),
    table(
      ['Week of', 'Downloads', 'Turned on'],
      shown.map((week) => [week.from, week.downloads === undefined ? '–' : whole(week.downloads), whole(week.new)])
    ),
    '',
    'wide'
  )}
  ${card(
    'Crashes each week',
    'For every 100 people, so that more people don’t look like more problems.',
    columns(
      shown.map((week) => ({
        week,
        parts: [perHundred(week)],
        says: `<b>${perHundred(week).toFixed(1)} per 100 people</b><span>${plural(week.crashes, 'crash', 'crashes')}</span>`
      })),
      (value) => String(value)
    ),
    table(
      ['Week of', 'Crashes', 'Per 100 people'],
      shown.map((week) => [week.from, whole(week.crashes), perHundred(week).toFixed(1)])
    ),
    '',
    'wide'
  )}
</section>`
}

/** How many of each week's new people were there again, week by week. Only whole weeks count. */
function stayed(all: Numbers['weeks'], every: Week[], shown: Week[]) {
  const there = (start: Week, later: number) => {
    const then = every[every.indexOf(start) + later]
    return then?.isOver ? (all[then.week]?.started_in?.[start.week] ?? 0) : undefined
  }
  const after = (later: number) => {
    const old = shown.filter((week) => week.new > 0 && there(week, later) !== undefined)
    return percent(
      old.reduce((sum, week) => sum + there(week, later)!, 0),
      old.reduce((sum, week) => sum + week.new, 0)
    )
  }
  const starts = shown.filter((week) => week.new > 0 && there(week, 1) !== undefined).slice(-12)
  if (starts.length === 0) return { after, chart: '<p class="empty">This needs two whole weeks.</p>' }
  const heads = Array.from({ length: LATER }, (_, i) => `<th scope="col">${i + 1}`).join('')
  const rows = starts.map((week) => {
    const cells = Array.from({ length: LATER }, (_, i) => {
      const count = there(week, i + 1)
      if (count === undefined) return '<td>'
      const share = Math.min(count / week.new, 1)
      const says = `<b>${whole(count)} of ${whole(week.new)}</b><span>${plural(i + 1, 'week', 'weeks')} after ${week.from}</span>`
      return `<td class="heat h${share > 0 ? Math.min(Math.ceil(share * 5), 5) : 0}${i > 4 ? ' end' : ''}" tabindex="0">${Math.round(share * 100)}%<span class="tip">${says}</span>`
    })
    return `<tr><th scope="row">${week.from}<td class="num">${whole(week.new)}${cells.join('')}`
  })
  const chart = `<div class="scrolls"><table class="stays"><thead><tr><th scope="col">Started<th scope="col" class="num">New${heads}</thead><tbody>${rows.join('')}</tbody></table></div><p class="note">The numbers at the top are weeks after the start.</p>`
  return { after, chart }
}

/** The names of the two colors, from the bottom up. */
const PARTS = ['back', 'new']

function columns(all: { week: Week; parts: number[]; says: string }[], label: (value: number) => string): string {
  const top = nice(Math.max(...all.map(({ parts }) => parts.reduce((a, b) => a + b, 0))))
  const every = Math.ceil(all.length / 6)
  const lines = [1, 0.5, 0].map((at) => `<i style="bottom:${at * 100}%"><span>${label(top * at)}</span></i>`)
  const bars = all.map(({ week, parts, says }, i) => {
    const boxes = parts.map((part, at) =>
      part > 0 ? `<s class="${PARTS[at]}" style="height:${((100 * part) / top).toFixed(2)}%"></s>` : ''
    )
    const side = i < all.length / 4 ? ' start' : i >= (all.length * 3) / 4 ? ' end' : ''
    const name = (all.length - 1 - i) % every === 0 ? week.from : ''
    const note = week.isOver ? '' : '<span>so far</span>'
    return `<div class="col${side}${week.isOver ? '' : ' runs'}" tabindex="0"><div class="stack">${boxes.reverse().join('')}</div><em>${name}</em><span class="tip"><span>Week of ${week.from}</span>${says}${note}</span></div>`
  })
  return `<div class="plot"><div class="lines" aria-hidden="true">${lines.join('')}</div><div class="cols">${bars.join('')}</div></div>`
}

/** The end of the scale: a round number that can be cut in half. */
function nice(most: number): number {
  if (most <= 0) return 2
  const power = 10 ** Math.floor(Math.log10(most))
  return [1, 2, 4, 6, 8, 10].map((step) => step * power).find((end) => end >= most)!
}

function bars(rows: Row[], of: number, what = 'People'): string {
  if (of === 0 || rows.length === 0) return '<p class="empty">Nothing yet.</p>'
  const items = rows.map(
    ({ name, count }) =>
      `<li tabindex="0"><span class="name">${safe(name)}</span><span class="bar"><s style="width:${Math.min((100 * count) / of, 100).toFixed(2)}%"></s></span><span class="value">${percent(count, of)}</span><span class="tip"><b>${whole(count)} of ${whole(of)}</b><span>${safe(name)}</span></span>`
  )
  const more = table(
    ['', what, 'Share'],
    rows.map(({ name, count }) => [safe(name), whole(count), percent(count, of)])
  )
  return `<ul class="bars">${items.join('')}</ul>${more}`
}

function table(heads: string[], rows: string[][]): string {
  const cells = (row: string[]) => row.map((cell, i) => `<td${i > 0 ? ' class="num"' : ''}>${cell}`).join('')
  const head = heads.map((name, i) => `<th scope="col"${i > 0 ? ' class="num"' : ''}>${name}`).join('')
  return `<details><summary>As a table</summary><div class="scrolls"><table><thead><tr>${head}</thead><tbody>${rows.map((row) => `<tr>${cells(row)}`).join('')}</tbody></table></div></details>`
}

function card(title: string, says: string, chart: string, more = '', legend = '', kind = ''): string {
  return `<figure class="card ${kind}"><figcaption><h2>${title}</h2><p>${says}</p>${legend}</figcaption>${chart}${more}</figure>`
}

function tile(label: string, value: string, delta: string, when: string): string {
  return `<div class="card tile"><p class="label">${label}</p><p class="value">${value}</p>${delta}<p class="when">${when}</p></div>`
}

/** Against the week before. The arrow and the words say it too, not only the color. */
function change(now: number, before: number | undefined, good: 'up' | 'down'): string {
  if (!before) return ''
  const by = Math.round((100 * (now - before)) / before)
  if (by === 0) return '<p class="delta">Same as the week before</p>'
  const goes = by > 0 ? 'up' : 'down'
  return `<p class="delta ${goes === good ? 'good' : 'bad'}">${by > 0 ? '▲' : '▼'} ${Math.abs(by)}% <span>${goes} from the week before</span></p>`
}

const nothing = (view: View) =>
  `<section class="card none"><h2>Nothing yet</h2><p>Data appears here within an hour after somebody turns statistics on.</p><p><a href="${address(view, { fake: true })}">See how it looks with fake data</a></p></section>`

function address(view: View, but: Partial<View>): string {
  const { fake, weeks } = { ...view, ...but }
  const parts = [fake ? 'fake' : '', weeks === DEFAULT ? '' : `weeks=${weeks}`].filter(Boolean)
  return parts.length > 0 ? `/?${parts.join('&amp;')}` : '/'
}

const EGG = `<svg viewBox="0 0 256 256" aria-hidden="true"><path d="M128 22C178 22 220 96 220 156C220 210 180 240 128 240C76 240 36 210 36 156C36 96 78 22 128 22Z" fill="#8f7cf8" stroke="#160e3a" stroke-width="16"/><g fill="#ffc533" stroke="#160e3a" stroke-width="8"><ellipse cx="93" cy="152" rx="26" ry="29"/><ellipse cx="163" cy="152" rx="26" ry="29"/></g><g fill="#160e3a"><ellipse cx="97" cy="154" rx="12" ry="16"/><ellipse cx="159" cy="154" rx="12" ry="16"/></g></svg>`

type Page = 'numbers' | 'reports'

function html(view: View, page: Page, body: string, note: string): string {
  const pages = [['/', 'numbers', 'Numbers'], ['/reports', 'reports', 'Reports']].map(
    ([path, name, title]) => `<a href="${path}${view.fake ? '?fake' : ''}"${name === page ? ' aria-current="page"' : ''}>${title}</a>`
  )
  const other = page === 'reports' ? `/reports${view.fake ? '' : '?fake'}` : address(view, { fake: !view.fake })
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex"><title>${view.fake ? 'Fake data: ' : ''}Clankemon in numbers</title><style>${STYLE}</style></head><body>
<header><h1>${EGG}Clankemon in numbers</h1>
<nav class="pages" aria-label="Pages">${pages.join('')}</nav>
<a class="switch" role="switch" aria-checked="${view.fake}" href="${other}">Fake data<i></i></a></header>
${view.fake ? '<p class="fake"><b>This is fake data.</b> None of it happened. It only shows how the page looks.</p>' : ''}
<main>${body}</main>
<footer>${note}</footer>
</body></html>`
}

const STYLE = `
:root{color-scheme:light dark;--paper:light-dark(#eceaf8,#17142f);--panel:light-dark(#f8f7fe,#25214b);--ink:light-dark(#2d2748,#f1efff);--soft:light-dark(#575175,#b9b4dc);
--line:light-dark(#2d27481f,#ffffff1f);--back:light-dark(#6a4ce2,#9887ef);--new:light-dark(#e0468a,#e24d8b);--track:light-dark(#6a4ce21a,#9887ef26);--good:light-dark(#006c10,#6fd672);--bad:light-dark(#b02a2b,#ff9a9a);
--h1:light-dark(#b3a6f2,#5a48b0);--h2:light-dark(#9887ef,#705cd0);--h3:light-dark(#7f69e8,#8a77e8);--h4:light-dark(#6a4ce2,#a99bf3);--h5:light-dark(#4f33bd,#cbc2fa);
--dark:#15132b;--i1:light-dark(var(--dark),#fff);--i2:light-dark(var(--dark),#fff);--i3:light-dark(#fff,var(--dark));--i4:light-dark(#fff,var(--dark));--i5:light-dark(#fff,var(--dark));
font:400 1rem/1.45 ui-rounded,system-ui,-apple-system,"Segoe UI",sans-serif}
*{box-sizing:border-box}body{margin:0;background:var(--paper);color:var(--ink);overflow-x:clip}h1,h2,p,ul,figure{margin:0;padding:0}
header,main,footer,.fake{max-width:1200px;margin-inline:auto;padding-inline:clamp(16px,4vw,40px)}
header{display:flex;align-items:center;justify-content:space-between;gap:16px;padding-block:20px}
h1{display:flex;align-items:center;gap:10px;font-size:clamp(1.2rem,4vw,1.7rem);line-height:1.1;letter-spacing:-.02em}h1 svg{width:40px;height:40px;flex:none}
h2{font-size:1.1rem;letter-spacing:-.01em}a{color:inherit}:focus-visible{outline:3px solid var(--new);outline-offset:2px;border-radius:6px}
.switch{display:inline-flex;align-items:center;gap:10px;min-height:44px;font-weight:700;text-decoration:none;white-space:nowrap}
.switch i{width:46px;height:26px;border-radius:99px;border:2px solid var(--soft);position:relative;flex:none}.switch i::after{content:"";position:absolute;inset:3px auto 3px 3px;width:16px;border-radius:50%;background:var(--soft)}
.switch[aria-checked=true] i{background:#fdc224;border-color:#fdc224}.switch[aria-checked=true] i::after{inset:3px 3px 3px auto;background:#2d2748}
.fake{background:#fdc224;color:#2d2748;border-radius:12px;padding-block:10px;width:min(1200px - 2*40px,100% - 2*clamp(16px,4vw,40px));padding-inline:16px}
nav{display:flex;flex-wrap:wrap;gap:6px;margin:16px 0}nav a{min-height:40px;display:grid;place-items:center;padding:0 14px;border-radius:99px;text-decoration:none;font-weight:600;color:var(--soft)}
nav a[aria-current]{background:var(--panel);color:var(--ink)}
.card{background:var(--panel);border-radius:16px;padding:18px 20px;min-width:0}
.top-row{display:grid;grid-template-columns:1.5fr repeat(4,1fr);gap:14px}.label{font-weight:600}.big{font-size:clamp(3.2rem,7vw,4.4rem);font-weight:700;line-height:1.05;letter-spacing:-.03em}
.tile{display:flex;flex-direction:column}.value{font-weight:700}.tile .value{font-size:2rem;line-height:1.2;letter-spacing:-.02em;margin-top:6px}.tile .label{min-height:2.9em;line-height:1.45}.tile .when{margin-top:auto;padding-top:4px}.when,.delta,figcaption p,.note,footer,.empty{color:var(--soft);font-size:.875rem}
.delta.good{color:var(--good);font-weight:700}.delta.bad{color:var(--bad);font-weight:700}.delta span{color:var(--soft);font-weight:400}
.grid{display:grid;grid-template-columns:repeat(6,1fr);gap:14px;margin-top:14px}.grid .card{grid-column:span 2;display:flex;flex-direction:column;gap:14px}.grid .wide{grid-column:span 3}
.legend{display:flex;gap:16px;margin-top:6px!important}.key{display:inline-flex;align-items:center;gap:7px;color:var(--ink)}.key::before{content:"";width:12px;height:12px;border-radius:3px;background:var(--back)}.key.new::before{background:var(--new)}
.plot{position:relative;margin-left:38px;flex:1;min-height:230px}.lines{position:absolute;inset:8px 0 26px}.lines i{position:absolute;left:0;right:0;border-top:1px solid var(--line)}.lines span{position:absolute;right:calc(100% + 8px);top:-.7em;font:400 .8rem/1.4 inherit;font-style:normal;color:var(--soft);font-variant-numeric:tabular-nums}
.cols{position:absolute;inset:8px 0 0;display:flex}.col{flex:1;min-width:0;position:relative;display:flex;flex-direction:column;align-items:center}.stack{flex:1;width:100%;display:flex;flex-direction:column;justify-content:flex-end;align-items:center;gap:2px;min-height:0}
.stack s{display:block;width:min(24px,70%);background:var(--back)}.stack s.new{background:var(--new)}.stack s:first-child{border-radius:4px 4px 0 0}.runs s{opacity:.45}
.col em{height:26px;font:400 .8rem/26px inherit;font-style:normal;font-size:.8rem;color:var(--soft);white-space:nowrap}.col:is(:hover,:focus) .stack{background:var(--track)}
.tip{display:none;position:absolute;z-index:3;bottom:calc(100% - 40px);left:50%;translate:-50% 0;width:max-content;max-width:240px;padding:9px 12px;border-radius:10px;background:light-dark(#2d2748,#f1efff);color:light-dark(#f1efff,#2d2748);font:400 .85rem/1.4 inherit;font-size:.85rem;text-align:left;pointer-events:none}
.tip>*{display:flex}.tip b{font-size:1rem}.tip .key{color:inherit}.tip .key::before{width:12px;height:3px}:is(:hover,:focus)>.tip{display:block}.start>.tip{left:0;translate:none}.end>.tip{left:auto;right:0;translate:none}
.bars{list-style:none;display:grid;gap:12px}.bars li{position:relative;display:grid;grid-template-columns:1fr auto;gap:3px 12px;align-items:center}.bars .name{grid-column:1/-1;font-size:.92rem}.bars .bar{height:12px;border-radius:0 4px 4px 0;background:var(--track)}.bars s{display:block;height:100%;border-radius:0 4px 4px 0;background:var(--back)}
.bars .value{min-width:3.2em;text-align:right;font-size:.92rem;font-variant-numeric:tabular-nums}.bars li:is(:hover,:focus) s{filter:brightness(1.12)}.bars .tip{bottom:100%}
table{border-collapse:collapse;width:100%;font-size:.88rem;font-variant-numeric:tabular-nums}th{font-weight:600;text-align:left;color:var(--soft);white-space:nowrap}th,td{padding:5px 8px 5px 0}.num{text-align:right}tbody tr{border-top:1px solid var(--line)}
.stays{border-collapse:separate;border-spacing:2px}.stays th,.stays td{padding:0 6px;height:28px;text-align:center}.stays th:first-child{text-align:left;padding-left:0}.stays .num{text-align:right;padding-right:10px}.stays .heat{position:relative;border-radius:4px;min-width:42px}.stays .tip{bottom:calc(100% + 4px)}
.h0{background:var(--track)}.h1{background:var(--h1);color:var(--i1)}.h2{background:var(--h2);color:var(--i2)}.h3{background:var(--h3);color:var(--i3)}.h4{background:var(--h4);color:var(--i4)}.h5{background:var(--h5);color:var(--i5)}
details{margin-top:auto;font-size:.88rem}summary{cursor:pointer;color:var(--soft);min-height:32px;align-content:center;width:max-content}.scrolls{overflow-x:auto}.stays{min-width:440px}
@media (hover:hover) and (min-width:700px){.wide .scrolls:has(.stays){overflow:visible}}
.pages{margin:0 auto 0 8px}.pages a[aria-current]{background:var(--panel);color:var(--ink)}.both{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,420px),1fr));gap:28px 20px;margin-top:10px}.both h2{margin-bottom:12px}.both h2 span{color:var(--soft);font-weight:400}
.reports{list-style:none;display:grid;gap:12px}.wrote{white-space:pre-wrap;overflow-wrap:anywhere;margin:6px 0 4px}.reports pre{margin:6px 0 0;max-height:320px;overflow:auto;font:400 .78rem/1.5 ui-monospace,monospace;white-space:pre-wrap;overflow-wrap:anywhere}
.none{padding:48px 24px;text-align:center;display:grid;gap:8px}footer{padding-block:28px 40px}
@media (max-width:1000px){.top-row{grid-template-columns:1fr 1fr}.hero{grid-column:1/-1}.grid .card{grid-column:span 3}.grid .wide{grid-column:1/-1}}
@media (max-width:620px){header{flex-wrap:wrap}.pages{order:1;width:100%;margin:0}.plot{margin-left:34px}.grid .card{grid-column:1/-1}.card{padding:16px}.top-row,.grid{gap:10px}.tile .value{font-size:1.7rem}h1{gap:8px}h1 svg{width:32px;height:32px}}
@media (forced-colors:active){.stack s,.bars s,.key::before{forced-color-adjust:none}}`
