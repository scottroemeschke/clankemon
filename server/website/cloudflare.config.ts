// The website: a Worker without code, which only hands out the files in site/. The headers are in site/_headers.
// It's here and not next to site/, so that `cf` is installed only once, with one version for both Workers.
import { defineConfig } from 'cf/config'

export default defineConfig({
  worker: {
    // The working name. Change it together with SITE.name in site/index.html.
    name: 'clankemon',
    compatibilityDate: '2026-12-26',
    // Its address. The domain is in the same account. GitHub's key can't change it, so there it isn't named and stays
    // as it is.
    domains: process.env.GITHUB_ACTIONS ? [] : ['clankemon.dev'],
    workersDev: false
  }
})
