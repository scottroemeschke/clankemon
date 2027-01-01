// Made-up numbers for looking at the dashboard before anybody is counted. They come out the same all week, and they
// fit together: whoever stays, started before.

import { dayOf, type Report } from './reports.ts'
import type { Numbers } from './sums.ts'
import { weekOf } from './week.ts'

const WEEK = 7 * 86_400_000
const HOW_MANY = 30

export function fake(now: number): Numbers {
  let seed = 7
  /** Around 1, a little more or less. */
  const about = () => {
    seed = (seed * 48_271) % 2_147_483_647
    return 0.88 + (0.24 * seed) / 2_147_483_647
  }
  const names = Array.from({ length: HOW_MANY }, (_, i) => weekOf(now - (HOW_MANY - 1 - i) * WEEK))
  const started = names.map((_, i) => {
    const news = i === 9 ? 2.6 : i === 10 ? 1.7 : i === 21 ? 1.9 : 1
    return Math.round((14 + 3.1 * i) * news * about())
  })
  const weeks: Numbers['weeks'] = {}
  const downloads: Numbers['downloads'] = {}
  const all = { windows: 0, linux: 0, mac: 0 }
  names.forEach((name, i) => {
    // The last week still runs.
    const part = i === HOW_MANY - 1 ? 0.45 : 1
    const fresh = Math.round(started[i]! * part)
    const started_in: Record<string, number> = {}
    for (let from = 0; from < i; from++) {
      // Newer versions keep more people.
      const stay = 0.24 + 0.006 * from + 0.46 * Math.exp(-(i - from) / 2.2)
      const count = Math.round(started[from]! * stay * about() * part)
      if (count > 0) started_in[names[from]!] = count
    }
    const back = Object.values(started_in).reduce((a, b) => a + b, 0)
    const people = fresh + back
    /** Each one out of `all` gets one of them, so the sum is right. */
    const split = (all: number, parts: Record<string, number>) => {
      let rest = all
      const out: Record<string, number> = {}
      const list = Object.entries(parts)
      list.forEach(([value, share], at) => {
        const count = at === list.length - 1 ? rest : Math.min(rest, Math.round(all * share * about()))
        rest -= count
        if (count > 0) out[value] = count
      })
      return out
    }
    const of = (all: number, share: number) => Math.round(all * share * about())
    const got = fresh / (0.3 + 0.003 * i)
    all.windows += of(got, 0.52)
    all.mac += of(got, 0.29)
    all.linux += of(got, 0.19)
    downloads[name] = { ...all }
    const crashes = Math.round(people * (0.075 - 0.0019 * i) * about() * (i === 21 ? 2.2 : 1))
    const version: Record<string, number> = i < 10 ? { '0.1.0': 1 } : i < 21 ? { '0.2.0': 0.72, '0.1.0': 0.28 } : { '0.3.0': 0.66, '0.2.0': 0.27, '0.1.0': 0.07 }
    weeks[name] = {
      messages: { started: fresh, week: back, 'first-egg': of(fresh, 0.71), crash: crashes },
      system: split(people, {
        'windows-11': 0.41,
        'macos-26': 0.27,
        'linux-gnome': 0.12,
        'linux-kde': 0.08,
        'linux-hyprland': 0.06,
        'windows-10': 0.06
      }),
      version: split(people, version),
      build: split(people, { download: 0.78, source: 0.22 }),
      ai: split(people, { off: 0.55, openrouter: 0.24, local: 0.14, other: 0.07 }),
      connected: split(fresh, { yes: 0.84, no: 0.16 }),
      agents: { 'claude-code': of(back, 0.68), codex: of(back, 0.31), opencode: of(back, 0.16), copilot: of(back, 0.09), pi: of(back, 0.04) },
      eggs: split(back, { '0': 0.22, '1-2': 0.43, '3-5': 0.25, more: 0.1 }),
      ended_badly: split(back, { yes: 0.05, no: 0.95 }),
      started_in,
      crashes: split(crashes, version)
    }
  })
  return { weeks, downloads }
}

export function fakeReports(now: number): Report[] {
  const all: [daysAgo: number, kind: Report['kind'], system: string, text: string, details?: string][] = [
    [0, 'bug', 'windows-11', 'It stays behind my second screen after the computer wakes up.\n\nI expected it in its corner.', 'version: 0.3.0\nscreens: 2560×1440 at 0,0, the main one; 1920×1080 at 2560,0\n\nThe program:\n09:14:02  INFO   screens   one is gone\n09:14:09  INFO   screens   2 again'],
    [1, 'wish', 'macos-26', 'Show two of them on the desktop at once.'],
    [2, 'wish', 'linux-hyprland', 'A setting for how high it jumps.'],
    [4, 'bug', 'linux-gnome', 'The chirp plays twice when an egg hatches.'],
    [9, 'bug', 'windows-10', 'The collection scrolls back to the top when I close a profile.', 'version: 0.2.0\n\nThe program:\nnothing']
  ]
  return all.map(([daysAgo, kind, system, text, details]) => ({
    day: dayOf(now - daysAgo * 86_400_000), kind, version: '0.3.0', build: 'download', system, text, details: details ?? null
  }))
}
