/* One live Ithmo window for the hero (hero/index.html, inside an iframe):
   the app's real UI against its mock core, as `npm run dev` in the app
   shows it at /?mock=online. `?os=mac|win` picks the computer. */
const params = new URLSearchParams(location.search)
const os = params.get('os') === 'win' ? 'win' : 'mac'

// The app reads which system it runs on from the browser (src/platform.ts:
// its ?os= override only works in the app's dev server). Each iframe is its
// own browser window, so this changes nothing outside it.
Object.defineProperty(navigator, 'userAgent', {
  configurable: true,
  get: () => (os === 'win' ? 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' : 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)'),
})

// The demo's starting point: paired and connected, with a few things on
// the Shelf and in the clipboard list (the mock core reads these)
params.set('shelf', '1')
params.set('clip', 'history')
history.replaceState(null, '', `${location.pathname}?${params}`)

const { installMockCore } = await import('../../../src/dev/mockCore')
installMockCore('online', os)
const { linkCores } = await import('./link')
linkCores(os, params.get('room') ?? 'solo')
await import('./mount')
