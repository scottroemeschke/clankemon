import { cloudflareTest, readD1Migrations } from '@cloudflare/vitest-plugin'
import { defineConfig } from 'vitest/config'

export default defineConfig(async () => ({
  plugins: [
    cloudflareTest({
      config: './cloudflare.config.ts',
      // Whatever is in your `.dev.vars`, the tests start without Sentry.
      miniflare: { bindings: { MIGRATIONS: await readD1Migrations('./migrations'), SENTRY_DSN: '' } }
    })
  ],
  test: { setupFiles: ['./test/setup.ts'] }
}))
