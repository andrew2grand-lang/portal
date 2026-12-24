/* Whether anybody can see the window (Mission 11 §6): a private text that was revealed doesn't stay readable
   in a window that was closed. Windows' web view isn't told, so the app says it: the same word on both sides,
   and said where it's found out. In the window itself: scripts/shelf-note.mjs. */
import { readFileSync } from 'node:fs'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { onHidden, windowShows } from './showing'

describe('the window can’t be seen any more', () => {
  afterEach(() => vi.unstubAllGlobals())
  it('is said by the web view, or by the app: whoever asked hears it either way, until they stop', () => {
    const page = Object.assign(new EventTarget(), { hidden: false })
    vi.stubGlobal('document', page)
    const heard = vi.fn()
    const stop = onHidden(heard)
    windowShows(true)
    page.dispatchEvent(new Event('visibilitychange'))
    expect(heard).not.toHaveBeenCalled()
    windowShows(false)
    expect(heard).toHaveBeenCalledTimes(1)
    page.hidden = true
    page.dispatchEvent(new Event('visibilitychange'))
    expect(heard).toHaveBeenCalledTimes(2)
    stop()
    windowShows(false)
    page.dispatchEvent(new Event('visibilitychange'))
    expect(heard).toHaveBeenCalledTimes(2)
  })
  it('the app says it where it finds out, in the word the window listens for', () => {
    const name = /SHOWING_EVENT = '([^']+)'/.exec(readFileSync('src/core/bridge.ts', 'utf8'))?.[1]
    const flips = /fn tell_the_core\(.*?\n\}/s.exec(readFileSync('src-tauri/src/window.rs', 'utf8'))?.[0]
    expect(name).toBe('portal:showing')
    expect(flips).toContain(`app.emit_to(MAIN, "${name}", on)`)
  })
})
