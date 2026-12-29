/** The week of a moment, in London's winter time, such as `2027-W01`. */
export function weekOf(ms: number): string {
  const day = new Date(ms)
  // A week belongs to the year that its Thursday is in.
  day.setUTCDate(day.getUTCDate() + 4 - (day.getUTCDay() || 7))
  const week = 1 + Math.floor((day.getTime() - Date.UTC(day.getUTCFullYear(), 0, 1)) / (7 * 86_400_000))
  return `${day.getUTCFullYear()}-W${String(week).padStart(2, '0')}`
}

/** When it starts: its Monday, at midnight. */
export function startOf(week: string): number {
  const [year = 0, number = 0] = week.split('-W').map(Number)
  // January 4 is always in the first week.
  const first = new Date(Date.UTC(year, 0, 4))
  return first.getTime() + (7 * (number - 1) + 1 - (first.getUTCDay() || 7)) * 86_400_000
}

export function isWeek(value: unknown): value is string {
  return typeof value === 'string' && /^20\d\d-W(0[1-9]|[1-4]\d|5[0-3])$/.test(value)
}
