// The Ithmo website: a first look (experiment). Its own Vite + React +
// Tailwind v4 project; nothing in the app imports from here.
//
// Pages are prerendered to static HTML: in dev by the plugin below (so
// `npm run dev` shows exactly what the build ships), in a build by
// scripts/prerender.mjs. Each page has its own small client script that
// hydrates it. The hero (hero/index.html) is a separate page, loaded into
// two iframes after first paint: the real app window against the mock core.
import { defineConfig } from 'vite'
import type { Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'

/** The beta feed the app itself reads (src-tauri/src/updates.rs BETA_FEED) */
export const BETA_FEED = 'https://raw.githubusercontent.com/andrew2grand-lang/ithmo-releases/main/beta.json'

export interface Feed {
  version: string | null
  date: string | null
}

/** `virtual:feed`: the latest beta, read once when the server or build
    starts, so the prerendered page already says it. The page reads the feed
    again live; if both fail it says "Free beta" without a number. */
function feed(): Plugin {
  let cached: Promise<Feed> | undefined
  const load = () =>
    (cached ??= fetch(BETA_FEED, { signal: AbortSignal.timeout(5000) })
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))))
      .then((j: { version?: string; pub_date?: string }) => ({ version: j.version ?? null, date: j.pub_date ?? null }))
      .catch(() => ({ version: null, date: null })))
  return {
    name: 'ithmo-feed',
    resolveId: (id) => (id === 'virtual:feed' ? '\0virtual:feed' : undefined),
    load: async (id) => (id === '\0virtual:feed' ? `export default ${JSON.stringify(await load())}` : undefined),
  }
}

/** Dev only: render each page on the server, as the build's prerender does */
function devPrerender(): Plugin {
  return {
    name: 'ithmo-dev-prerender',
    apply: 'serve',
    transformIndexHtml: {
      order: 'pre',
      async handler(html, ctx) {
        const m = /<!--ssr:([a-z]+)-->/.exec(html)
        if (!m || !ctx.server) return html
        const { render } = (await ctx.server.ssrLoadModule('/src/entry-server.tsx')) as typeof import('./src/entry-server')
        return html.replace(m[0], render(m[1] as never))
      },
    },
  }
}

export default defineConfig({
  plugins: [react(), tailwindcss(), feed(), devPrerender()],
  server: {
    port: 5190,
    // The hero renders the app's own window: its files live one level up
    fs: { allow: ['..'] },
  },
  preview: { port: 5191 },
  // One React for the site and the app's components (they live in ../src
  // and would otherwise find the app's own copy)
  resolve: { dedupe: ['react', 'react-dom'] },
  build: {
    target: 'es2022',
    cssCodeSplit: true,
    // Every browser the site supports preloads modules itself
    modulePreload: { polyfill: false },
    rollupOptions: {
      input: {
        home: 'index.html',
        faq: 'faq/index.html',
        changelog: 'changelog/index.html',
        hero: 'hero/index.html',
      },
      output: {
        // React, shared by the pages and the hero: its own long-cached file
        manualChunks: (id) => (/node_modules\/(react|react-dom|scheduler)\//.test(id) ? 'react' : /\/brand\//.test(id) ? 'brand' : undefined),
      },
    },
  },
})
