/* The browser preview answers as the core does (Mission 11 §1.2): the rows of
   src-tauri/tests/fixtures/answers.json, one after the other, against
   mockCore.ts. The same rows run against the real core, through the window's own
   commands and after a real transfer, in src-tauri/tests/answers.rs. */
import { readFileSync } from 'node:fs'
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'
import type { CoreHistoryEntry, CoreSnapshot } from '../core/bridge'

interface Row {
  cmd: string
  args: Record<string, unknown>
  answer?: unknown
  refused?: string
  refusedWith?: string
  changes?: boolean
}
const { rows } = JSON.parse(readFileSync('src-tauri/tests/fixtures/answers.json', 'utf8')) as { rows: Row[] }

let invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
const ids: Record<string, string> = {
  $stranger: 'f0'.repeat(16),
  $noTransfer: '00000000deadbeef',
  $noLine: '00000000deadbeef',
  $noShelf: 'f0'.repeat(16),
  $file: '/Users/sam/Desktop/plan.pdf',
}
/** The row's `$names` as the ids they stand for */
const real = <T>(x: T): T => JSON.parse(JSON.stringify(x).replace(/"(\$\w+)"/g, (_, name: string) => JSON.stringify(ids[name] ?? `no ${name}`))) as T

const snapshot = () => invoke('portal_snapshot') as Promise<CoreSnapshot>
/** What a row mustn't change unless it says so */
const scene = async () => {
  const s = await snapshot()
  const history = (await invoke('portal_history')) as CoreHistoryEntry[]
  return JSON.stringify([
    s.transfers.map((t) => [t.id, t.phase]),
    s.peers.map((p) => [p.id, p.name, p.paired, p.incoming, p.disconnected, p.yours, p.clip?.mine, p.clip?.to]),
    s.pairing?.peerId,
    s.shelf.map((i) => [i.id, i.name, i.preview]),
    s.clips.map((c) => c.id),
    s.next.map((n) => n.id),
    history.map((h) => h.id),
  ])
}

describe('the preview answers as the core does', () => {
  beforeAll(async () => {
    // No page here: the little of one that the preview's core uses
    vi.useFakeTimers()
    vi.stubGlobal('window', globalThis)
    vi.stubGlobal('location', { search: '?shelf=1&clip=history' })
    vi.stubGlobal('document', { body: { dataset: {} } })
    const { installMockCore } = await import('./mockCore')
    installMockCore('done-in', 'mac')
    invoke = (await import('@tauri-apps/api/core')).invoke
    const s = await snapshot()
    const history = (await invoke('portal_history')) as CoreHistoryEntry[]
    const got = s.transfers.find((t) => t.phase === 'done' && t.direction === 'in')
    ids.$received = got?.id ?? 'none'
    ids.$inHistory = history.find((h) => h.direction === 'in' && h.items[0].name === got?.items[0].name)?.id ?? 'none'
    ids.$sent = history.find((h) => h.direction === 'out' && h.canSendAgain)?.id ?? 'none'
    ids.$computer = s.peers[0].id
    ids.$shelf = s.shelf.find((i) => i.preview === 'Flat 3, 18 Example Road')?.id ?? 'none'
  })
  afterAll(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('has a delivery whose line in History has an id of its own', () => {
    expect(ids.$received).toMatch(/^[0-9a-f]{16}$/)
    expect(ids.$inHistory).toMatch(/^[0-9a-f]{16}$/)
    expect(ids.$inHistory).not.toBe(ids.$received)
  })

  for (const [i, row] of rows.entries()) {
    it(`${i + 1}. ${row.cmd} ${JSON.stringify(row.args)}`, async () => {
      const before = await scene()
      const said = await invoke(row.cmd, real(row.args)).then(
        (answer) => ({ answer }),
        (e: unknown) => ({ refused: String(e) }),
      )
      if (row.refusedWith) expect((said as { refused?: string }).refused).toContain(row.refusedWith)
      else if (row.refused) expect(said).toEqual({ refused: row.refused })
      else expect(said).toEqual({ answer: real(row.answer ?? null) })
      if (row.changes) expect(await scene()).not.toBe(before)
      else expect(await scene()).toBe(before)
    })
  }
})
