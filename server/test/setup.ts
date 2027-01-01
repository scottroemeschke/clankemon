import { applyD1Migrations } from 'cloudflare:test'
import { env } from 'cloudflare:workers'
import { beforeEach } from 'vitest'

const { DB, MIGRATIONS } = env as typeof env & { MIGRATIONS: Parameters<typeof applyD1Migrations>[1] }

beforeEach(async () => {
  await applyD1Migrations(DB, MIGRATIONS)
  await DB.batch([DB.prepare('DELETE FROM messages'), DB.prepare('DELETE FROM sums'), DB.prepare('DELETE FROM today'), DB.prepare('DELETE FROM downloads'), DB.prepare('DELETE FROM reports')])
})
