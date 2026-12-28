// The server of Clankemon: one Worker and one database. What it's for, and why it's this small, is in
// docs/program/analytics.md. How to start it is in docs/program/releasing.md.
import { bindings, defineConfig, triggers } from 'cf/config'

export default defineConfig({
  worker: {
    name: 'clankemon-counts',
    entrypoint: 'src/index.ts',
    compatibilityDate: '2026-12-26',
    // Its address. The domain is in the same account, and the first release connects it.
    domains: ['counts.clankemon.dev'],
    workersDev: false,
    // A preview would be a second address that writes into the same database.
    previewUrls: false,
    env: {
      DB: bindings.d1({
        name: 'clankemon-counts',
        // `cf d1 create` says which one. It's no secret. As long as it's this one with only zeros, `publish.sh` skips the server.
        id: '00000000-0000-4000-8000-000000000000'
      }),
      // Whoever sends more than this in a minute has to wait. Many people can share one address, such as in an office.
      SLOWLY: bindings.rateLimit({ namespace: '7301', simple: { limit: 30, period: 60 } })
    },
    // Every hour: the sums, crashes that didn't reach Sentry, and deleting what's too old.
    triggers: [triggers.scheduled({ schedule: '7 * * * *' })],
    observability: {
      // The invocation logs would have the IP address of everybody who sends something. Only our own lines stay.
      logs: { enabled: true, invocationLogs: false },
      traces: { enabled: false }
    }
  }
})
