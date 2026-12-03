// After `vite build` (the pages and their scripts) and the SSR build of
// src/entry-server.tsx: render each page into its HTML file, so the site
// is static HTML that each page's small script then hydrates.
import { readFileSync, rmSync, writeFileSync } from 'node:fs'

const { render } = await import('../dist-ssr/entry-server.js')
const pages = { home: 'dist/index.html', faq: 'dist/faq/index.html', changelog: 'dist/changelog/index.html' }
for (const [page, file] of Object.entries(pages)) {
  const html = readFileSync(file, 'utf8')
  const marker = `<!--ssr:${page}-->`
  if (!html.includes(marker)) throw new Error(`${file}: no ${marker}`)
  // The page's stylesheet (10 KB compressed) goes inline: one round trip
  // fewer before the first paint
  const inlined = html.replace(/<link rel="stylesheet"(?: crossorigin)? href="(\/assets\/[^"]+\.css)">/g, (_, href) => `<style>${readFileSync(`dist${href}`, 'utf8')}</style>`)
  writeFileSync(file, inlined.replace(marker, render(page)))
  console.log(`prerendered ${file}`)
}
rmSync('dist-ssr', { recursive: true, force: true })
