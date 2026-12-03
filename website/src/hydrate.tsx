import { StrictMode } from 'react'
import type { ReactNode } from 'react'
import { createRoot, hydrateRoot } from 'react-dom/client'

/** Wake the prerendered page up (or draw it, if it wasn't prerendered) */
export function hydrate(page: ReactNode) {
  const root = document.getElementById('root')!
  const app = <StrictMode>{page}</StrictMode>
  if (root.firstElementChild) hydrateRoot(root, app)
  else createRoot(root).render(app)
}
