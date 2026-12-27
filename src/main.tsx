import { createRoot } from 'react-dom/client'
import './styles/base.css'
import { pressOnce } from './engine/pressing'
import { isWriting } from './engine/shelfNote'
import { startTheme } from './window/startTheme'
import { stayLoaded } from './window/stayLoaded'

// First of all, before anything is waited for: the page is in its theme before anything is drawn,
// so opening never flashes (scripts/first-paint.mjs). The app takes over from here (useThemeEffect).
document.documentElement.dataset.theme = startTheme(window.matchMedia('(prefers-color-scheme: dark)').matches)

// In every window: nothing loads the page again, so nothing that was typed goes with it
stayLoaded(window, { dev: import.meta.env.DEV, typed: isWriting })
// …and a key that's held down presses once
pressOnce(window)

// Ithmo's pop-up over the desktop (Mission 11 §7.1): its page has no ground at all (base.css), and it's always in
// the dark theme, whatever Ithmo or the computer is set to (the owner's decision, Mission 12 item 38)
const params = new URLSearchParams(window.location.search)
const popup = params.get('view') === 'popup'
if (popup) Object.assign(document.documentElement.dataset, { view: 'popup', theme: 'dark' })

// Dev only: /?mock=<scenario>&os=mac|win runs the real app's UI against a fake core
const mock = import.meta.env.DEV && !popup ? params.get('mock') : null
if (mock) {
  const { installMockCore } = await import('./dev/mockCore')
  installMockCore(mock, params.get('os') === 'win' ? 'win' : 'mac')
}

// Dev only: /?glow=sending|receiving|working shows the edge glow alone (performance trace)
const glow = import.meta.env.DEV ? params.get('glow') : null
if (glow === 'sending' || glow === 'receiving' || glow === 'working') {
  const { GlowBench } = await import('./dev/GlowBench')
  createRoot(document.getElementById('root')!).render(<GlowBench mode={glow} />)
} else if (popup) {
  // Without the app behind it, so that it's there sooner. In a browser: with a made-up app around it
  const preview = import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)
  if (preview) (await import('./dev/popupShell')).installPopupShell(params)
  const Page = preview ? (await import('./dev/PopupPreview')).PopupPreview : (await import('./window/Popup')).Popup
  createRoot(document.getElementById('root')!).render(<Page />)
} else {
  const { default: App } = await import('./App.tsx')
  // (Without React's StrictMode: while Ithmo is made it mounts everything twice, and on a busy computer a sheet that
  // fades in stayed invisible then. A released Ithmo mounts once: what's tried out has to be the same.)
  createRoot(document.getElementById('root')!).render(<App />)
}
