// The server of Clankemon: one Worker and one database. What it's for, and why it's this small, is in
// docs/program/analytics.md. How to start it is in docs/program/releasing.md.
import { bindings, defineConfig, triggers } from 'cf/config'

export default defineConfig({
  worker: {
    name: 'clankemon-counts',
    entrypoint: 'src/index.ts',
    compatibilityDate: '2026-12-26',
    // The program sends to the first one. The dashboard is on the second one, behind Cloudflare's login. The domain is in
    // the same account. GitHub's key can't change them, so there they aren't named and stay as they are.
    domains: process.env.GITHUB_ACTIONS ? [] : ['counts.clankemon.dev', 'stats.clankemon.dev'],
    workersDev: false,
    // A preview would be a second address that writes into the same database.
    previewUrls: false,
    // One message takes a few. More is a mistake, or somebody who wants us to pay.
    limits: { cpuMs: 100 },
    env: {
      DB: bindings.d1({
        name: 'clankemon-counts',
        // `cf d1 create` says which one. It's no secret. It's empty until `just publish` brings the server, by hand.
        id: '61ed0dd2-37cf-4a72-bd59-3c91aba2733c'
      }),
      // Whoever sends more than this in a minute has to wait. Many people can share one address, such as in an office.
      SLOWLY: bindings.rateLimit({ namespace: '7301', simple: { limit: 30, period: 60 } }),
      // For bug reports and wishes. Nobody writes more than three in a minute.
      RARELY: bindings.rateLimit({ namespace: '7302', simple: { limit: 3, period: 60 } })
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
