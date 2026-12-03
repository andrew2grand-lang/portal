import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { IconContext } from '@phosphor-icons/react'
import '../../../src/styles/base.css'
import './hero.css'
import { CoreProvider } from '../../../src/core/CoreProvider'
import { PortalWindow } from '../../../src/window/PortalWindow'
import { APP_NAME, hostSide } from '../../../src/platform'

const iconDefaults = { weight: 'regular' as const, size: 16, 'aria-hidden': true }

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <IconContext value={iconDefaults}>
      <CoreProvider>
        <main className="hero-app">
          <h1 className="sr-only">{APP_NAME}</h1>
          <PortalWindow side={hostSide} native />
          {/* macOS draws these over the app's title bar */}
          {hostSide === 'mac' && (
            <span className="traffic" aria-hidden>
              <span />
              <span />
              <span />
            </span>
          )}
        </main>
      </CoreProvider>
    </IconContext>
  </StrictMode>,
)

// Ready once the window has its first snapshot and its fonts: the page
// around it fades it in over the still outline
const ready = async () => {
  while (!document.querySelector('[data-os] h2, [data-os] [role="tablist"]')) await new Promise((r) => requestAnimationFrame(r))
  await document.fonts.ready
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
  if (window.parent !== window) window.parent.postMessage({ type: 'ithmo-hero', os: hostSide, event: 'ready' }, location.origin)
}
void ready()
