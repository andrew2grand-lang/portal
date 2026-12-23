/* The preview's Shelf says no where the core does, in the core's own words
   (Mission 11 §6; crates/portal-core/src/node/shelf.rs): what's typed must still
   be there then, and a preview that keeps everything could never show it. */
import { readFileSync } from 'node:fs'
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'
import type { CoreSnapshot } from '../core/bridge'

const core = readFileSync('crates/portal-core/src/node/shelf.rs', 'utf8')
let invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
const shelf = async () => ((await invoke('portal_snapshot')) as CoreSnapshot).shelf
const add = (text: string) => invoke('portal_shelf_add', { name: '', text, private: false }).then(() => null, String)

describe('the preview’s Shelf', () => {
  beforeAll(async () => {
    vi.useFakeTimers()
    vi.stubGlobal('window', globalThis)
    vi.stubGlobal('location', { search: '?shelf=long' })
    vi.stubGlobal('document', { body: { dataset: {} } })
    const { installMockCore } = await import('./mockCore')
    installMockCore('online', 'mac')
    invoke = (await import('@tauri-apps/api/core')).invoke
  })
  afterAll(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('has a long note on it, whose row shows only its first two lines', async () => {
    const [item] = await shelf()
    const whole = String(await invoke('portal_shelf_reveal', { id: item.id }))
    expect(whole.split('\n').length).toBeGreaterThan(12)
    expect(item.preview).toBe(`${whole.split('\n').filter(Boolean).slice(0, 2).join('\n')}…`)
  })

  it('refuses what the core refuses, and keeps nothing of it', async () => {
    const before = await shelf()
    const said = [await add('  \n '), await add('a'.repeat(64 * 1024 + 1)), await add('語'.repeat(21_846))]
    expect(said).toEqual(['Nothing to keep: the text is empty.', 'Too long for the Shelf (64 KB at most). Send it as a file instead.', 'Too long for the Shelf (64 KB at most). Send it as a file instead.'])
    for (const words of said) expect(core).toContain(words!)
    expect(await shelf()).toEqual(before)
  })

  it('is full at the core’s number', async () => {
    const most = Number(/pub const MAX_ITEMS: usize = (\d+);/.exec(readFileSync('crates/portal-core/src/shelf.rs', 'utf8'))?.[1])
    for (let i = (await shelf()).length; i < most; i++) expect(await add(`note ${i}`)).toBeNull()
    expect(await add('one more')).toBe(`The Shelf holds ${most} items. Remove one first.`)
    expect(core).toContain('"The Shelf holds {} items. Remove one first."')
    expect(await shelf()).toHaveLength(most)
  })
})
