/** Run when the browser has a moment (after first paint, not during it) */
export function whenIdle(fn: () => void, timeout = 1500) {
  if (typeof window.requestIdleCallback === 'function') window.requestIdleCallback(fn, { timeout })
  else globalThis.setTimeout(fn, 200)
}
