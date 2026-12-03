/* Prerender: each page to static HTML (scripts/prerender.mjs in a build,
   the dev plugin in vite.config.ts while working) */
import { StrictMode } from 'react'
import { renderToString } from 'react-dom/server'
import { pages } from './pages'
import type { PageName } from './pages'

export function render(page: PageName): string {
  const Page = pages[page]
  return renderToString(
    <StrictMode>
      <Page />
    </StrictMode>,
  )
}
